use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::ai::{AdviceContext, Advisor, Profile};
use crate::analysis::{self as an, Snapshot, Window};
use crate::aqi::{self, Level};
use crate::db::{self, City, Hour};
use crate::error::{ApiError, ApiResult};
use crate::forecast;
use crate::lang::Lang;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub advisor: Arc<Advisor>,
    pub tz_offset: i64,
    /// Telegram bot username (without @) when the bot is enabled.
    pub bot_username: Option<String>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({ "ok": true })) }))
        .route("/api/status", get(status))
        .route("/api/cities", get(list_cities))
        .route("/api/cities/{slug}", get(city_detail))
        .route("/api/cities/{slug}/advice", post(advice))
        .route("/api/cities/{slug}/export.csv", get(export_csv))
        .route("/api/cities/{slug}/weekly", get(weekly_report))
        .route("/api/ranking", get(ranking))
        .route("/api/digest", get(digest))
        .route("/api/accuracy", get(accuracy))
        .route("/api/openapi.json", get(openapi))
        .route("/api/docs", get(docs))
        .route("/api/metrics", get(metrics_endpoint))
        .route_layer(axum::middleware::from_fn(crate::metrics::track))
        .with_state(state)
}

async fn status(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let latest = db::latest_observation(&s.pool, &an::now_hour()).await?;
    let age = latest.as_deref().and_then(an::age_minutes);
    Ok(Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "uptimeSeconds": crate::metrics::STARTED.elapsed().as_secs(),
        "freshness": {
            "latestObservation": latest,
            "ageMinutes": age,
            "stale": age.is_none_or(|a| a > an::STALE_AFTER_MIN),
        },
        "lastRun": db::last_run(&s.pool).await?,
        "storedHours": db::total_hours(&s.pool).await?,
        "ai": { "enabled": s.advisor.model().is_some(), "model": s.advisor.model() },
        "telegram": { "enabled": s.bot_username.is_some(), "username": s.bot_username },
        "source": "Open-Meteo Air Quality API (CAMS)",
    })))
}

async fn find_city(pool: &SqlitePool, slug: &str) -> ApiResult<City> {
    db::city_by_slug(pool, slug)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Город «{slug}» не найден")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CityCard {
    #[serde(flatten)]
    city: City,
    current: Option<Snapshot>,
    change_24h: Option<f64>,
    #[serde(rename = "pm25Avg24h")]
    avg_pm25_24h: Option<f64>,
}

async fn city_cards(pool: &SqlitePool, now: &str) -> ApiResult<Vec<CityCard>> {
    let cities = db::cities(pool).await?;
    let all = db::hours(pool, None, &an::shift(now, -25), now).await?;
    Ok(cities
        .into_iter()
        .map(|city| {
            let hours: Vec<Hour> = all
                .iter()
                .filter(|h| h.city_id == city.id)
                .cloned()
                .collect();
            let cur = an::current(&hours, now);
            CityCard {
                current: cur.and_then(an::snapshot),
                change_24h: cur.and_then(|c| an::change_24h(&hours, c)),
                avg_pm25_24h: an::avg_pm25(&hours, &an::shift(now, -24), now),
                city,
            }
        })
        .collect())
}

async fn list_cities(State(s): State<AppState>) -> ApiResult<Json<Vec<CityCard>>> {
    Ok(Json(city_cards(&s.pool, &an::now_hour()).await?))
}

/// Rule-based country summary; also the fallback when AI is off.
pub fn digest_rules(rows: &[(String, f64, Option<f64>)], lang: Lang) -> String {
    if rows.is_empty() {
        return format!(
            "• {}",
            lang.pick3(
                "Данных пока нет — сборщик ещё загружает информацию.",
                "No data yet — the collector is still downloading it.",
                "Әзірге деректер жоқ — жинағыш ақпаратты жүктеп жатыр."
            )
        );
    }
    let mut sorted = rows.to_vec();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let worst = &sorted[0];
    let best = &sorted[sorted.len() - 1];
    let bad = sorted.iter().filter(|r| r.1 > 100.0).count();
    let level = Level::from_aqi(worst.1);
    let mut lines = match lang {
        Lang::Ru => vec![
            format!(
                "Хуже всего воздух в городе {}: AQI {:.0} — «{}».",
                worst.0,
                worst.1,
                level.label()
            ),
            format!("Чище всего — {}: AQI {:.0}.", best.0, best.1),
            format!("AQI выше 100 в {} из {} городов.", bad, sorted.len()),
        ],
        Lang::En => vec![
            format!(
                "The worst air is in {}: AQI {:.0} — “{}”.",
                worst.0,
                worst.1,
                level.label_in(lang)
            ),
            format!("The cleanest is {}: AQI {:.0}.", best.0, best.1),
            format!("AQI is above 100 in {} of {} cities.", bad, sorted.len()),
        ],
        Lang::Kk => vec![
            format!(
                "Ауасы ең ластанған қала — {}: AQI {:.0} — «{}».",
                worst.0,
                worst.1,
                level.label_in(lang)
            ),
            format!("Ауасы ең таза — {}: AQI {:.0}.", best.0, best.1),
            format!("AQI 100-ден жоғары қалалар: {} / {}.", bad, sorted.len()),
        ],
    };
    if let Some(jump) = sorted
        .iter()
        .filter(|r| r.2.is_some_and(|c| c >= 30.0))
        .max_by(|a, b| a.2.unwrap_or(0.0).total_cmp(&b.2.unwrap_or(0.0)))
    {
        let change = jump.2.unwrap_or(0.0);
        lines.push(match lang {
            Lang::Ru => format!(
                "Сильнее всего за сутки ухудшилось в городе {}: +{change:.0} AQI.",
                jump.0
            ),
            Lang::En => format!(
                "The biggest jump in 24 hours: {} (+{change:.0} AQI).",
                jump.0
            ),
            Lang::Kk => format!(
                "Тәулік ішінде ең қатты нашарлаған — {} (+{change:.0} AQI).",
                jump.0
            ),
        });
    }
    lines
        .into_iter()
        .map(|l| format!("• {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Deserialize)]
struct LangQuery {
    lang: Option<Lang>,
}

fn city_name(city: &City, lang: Lang) -> String {
    match lang {
        Lang::Ru => city.name.clone(),
        Lang::En => city.name_en.clone(),
        Lang::Kk if !city.name_kk.is_empty() => city.name_kk.clone(),
        Lang::Kk => city.name.clone(),
    }
}

async fn digest(
    State(s): State<AppState>,
    Query(q): Query<LangQuery>,
) -> ApiResult<Json<crate::ai::Advice>> {
    let lang = q.lang.unwrap_or_default();
    let now = an::now_hour();
    let cards = city_cards(&s.pool, &now).await?;
    let rows: Vec<(String, f64, Option<f64>)> = cards
        .iter()
        .filter_map(|c| {
            c.current
                .as_ref()
                .map(|cur| (city_name(&c.city, lang), cur.aqi, c.change_24h))
        })
        .collect();
    let data: Vec<Value> = cards
        .iter()
        .filter_map(|c| {
            c.current.as_ref().map(|cur| {
                json!({ "city": city_name(&c.city, lang), "aqi": cur.aqi,
                        "level": cur.category.key.label_in(lang),
                        "pm25": cur.pm25, "aqiChange24h": c.change_24h })
            })
        })
        .collect();
    let data_json = serde_json::to_string(&data).unwrap_or_default();
    let advice = s
        .advisor
        .digest(
            &data_json,
            digest_rules(&rows, lang),
            format!("digest:{lang:?}:{now}"),
            lang,
        )
        .await;
    Ok(Json(advice))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Point {
    ts: String,
    aqi: Option<f64>,
    pm25: Option<f64>,
    forecast: bool,
    /// Taza Aua correction of the CAMS forecast (forecast hours only, when enough history exists).
    #[serde(skip_serializing_if = "Option::is_none")]
    aqi_adjusted: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Worst {
    ts: String,
    aqi: f64,
    pm25: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    #[serde(rename = "pm25Avg24h")]
    avg_pm25_24h: Option<f64>,
    #[serde(rename = "pm25Avg7d")]
    avg_pm25_7d: Option<f64>,
    #[serde(rename = "pm25Avg30d")]
    avg_pm25_30d: Option<f64>,
    who_days_exceeded_30d: usize,
    days_with_data_30d: usize,
    worst_7d: Option<Worst>,
    next_24h_aqi_min: Option<f64>,
    next_24h_aqi_max: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CityDetail {
    city: City,
    now: String,
    current: Option<Snapshot>,
    change_24h: Option<f64>,
    series: Vec<Point>,
    hourly_profile: Vec<Option<f64>>,
    heatmap: Vec<an::HeatmapDay>,
    best_window: Option<Window>,
    stats: Stats,
    tz_offset_hours: i64,
}

fn next_24h_range(hours: &[Hour], now: &str) -> (Option<f64>, Option<f64>) {
    let end = an::shift(now, 24);
    let values: Vec<f64> = hours
        .iter()
        .filter(|h| h.ts.as_str() > now && h.ts.as_str() <= end.as_str())
        .filter_map(an::aqi_of)
        .collect();
    (
        values.iter().copied().reduce(f64::min).map(f64::round),
        values.iter().copied().reduce(f64::max).map(f64::round),
    )
}

async fn city_detail(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> ApiResult<Json<CityDetail>> {
    let city = find_city(&s.pool, &slug).await?;
    let now = an::now_hour();
    let hours = db::hours(
        &s.pool,
        Some(city.id),
        &an::shift(&now, -30 * 24),
        &an::shift(&now, 96),
    )
    .await?;
    let past: Vec<Hour> = hours.iter().filter(|h| h.ts <= now).cloned().collect();
    let week_ago = an::shift(&now, -7 * 24);

    let cur = an::current(&hours, &now);
    let correction = correction_state(&s.pool, Some(city.id), 30, &now).await?;
    let factors = correction.factors;
    let correction_active =
        forecast::is_active(&factors) && forecast::helps(&correction.raw, &correction.adjusted);
    let now_t = an::parse_ts(&now);
    let series = hours
        .iter()
        .filter(|h| h.ts >= week_ago)
        .map(|h| {
            let forecast = h.ts > now;
            let aqi = an::aqi_of(h).map(f64::round);
            let lead = an::parse_ts(&h.ts)
                .zip(now_t)
                .map(|(t, n)| (t - n).num_minutes() as f64 / 60.0);
            Point {
                ts: h.ts.clone(),
                aqi,
                pm25: h.pm2_5.map(aqi::round1),
                forecast,
                aqi_adjusted: match (forecast && correction_active, aqi, lead) {
                    (true, Some(a), Some(l)) => {
                        Some((a * forecast::factor_at(&factors, l, |f| f.aqi)).round())
                    }
                    _ => None,
                },
            }
        })
        .collect();
    let (who_exceeded, who_days) = an::who_days_exceeded(&past, s.tz_offset);
    let (next_min, next_max) = next_24h_range(&hours, &now);

    Ok(Json(CityDetail {
        current: cur.and_then(an::snapshot),
        change_24h: cur.and_then(|c| an::change_24h(&hours, c)),
        series,
        hourly_profile: an::hourly_profile(&past, s.tz_offset),
        heatmap: an::heatmap(&past, s.tz_offset),
        best_window: an::best_window(&hours, &now, s.tz_offset, 2),
        stats: Stats {
            avg_pm25_24h: an::avg_pm25(&past, &an::shift(&now, -24), &now),
            avg_pm25_7d: an::avg_pm25(&past, &week_ago, &now),
            avg_pm25_30d: an::avg_pm25(&past, &an::shift(&now, -30 * 24), &now),
            who_days_exceeded_30d: who_exceeded,
            days_with_data_30d: who_days,
            worst_7d: an::worst(&past, &week_ago, &now).map(|h| Worst {
                ts: h.ts.clone(),
                aqi: an::aqi_of(h).unwrap_or_default().round(),
                pm25: h.pm2_5.map(aqi::round1),
            }),
            next_24h_aqi_min: next_min,
            next_24h_aqi_max: next_max,
        },
        tz_offset_hours: s.tz_offset,
        now,
        city,
    }))
}

#[derive(Deserialize)]
struct RankingQuery {
    period: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RankingItem {
    slug: String,
    name: String,
    name_en: String,
    region: String,
    region_en: String,
    name_kk: String,
    region_kk: String,
    avg_pm25: Option<f64>,
    avg_aqi: Option<f64>,
    max_aqi: Option<f64>,
    category: Option<aqi::Category>,
    hours: i64,
}

async fn ranking(
    State(s): State<AppState>,
    Query(q): Query<RankingQuery>,
) -> ApiResult<Json<Value>> {
    let period = q.period.unwrap_or_else(|| "7d".into());
    let hours_back = match period.as_str() {
        "24h" => 24,
        "7d" => 7 * 24,
        "30d" => 30 * 24,
        other => {
            return Err(ApiError::BadRequest(format!(
                "Неизвестный период «{other}» (24h, 7d, 30d)"
            )));
        }
    };
    let now = an::now_hour();
    let cities = db::cities(&s.pool).await?;
    let rows = db::ranking(&s.pool, &an::shift(&now, -hours_back), &now).await?;
    let mut items: Vec<RankingItem> = cities
        .into_iter()
        .map(|c| {
            let row = rows.iter().find(|r| r.city_id == c.id);
            let avg_aqi = row.and_then(|r| r.avg_aqi).map(f64::round);
            RankingItem {
                avg_pm25: row.and_then(|r| r.avg_pm25).map(aqi::round1),
                max_aqi: row.and_then(|r| r.max_aqi).map(f64::round),
                category: avg_aqi.map(|a| Level::from_aqi(a).category()),
                hours: row.map_or(0, |r| r.hours),
                avg_aqi,
                slug: c.slug,
                name: c.name,
                name_en: c.name_en,
                region: c.region,
                region_en: c.region_en,
                name_kk: c.name_kk,
                region_kk: c.region_kk,
            }
        })
        .collect();
    items.sort_by(|a, b| {
        b.avg_pm25
            .unwrap_or(-1.0)
            .total_cmp(&a.avg_pm25.unwrap_or(-1.0))
    });
    Ok(Json(json!({ "period": period, "items": items })))
}

#[derive(Deserialize)]
struct AdviceRequest {
    profile: Option<Profile>,
    lang: Option<Lang>,
    question: Option<String>,
}

/// Client address forwarded by the frontend proxy (from Caddy's X-Forwarded-For).
fn client_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-client-ip")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().chars().take(64).collect::<String>())
        .filter(|v| !v.is_empty())
}

async fn advice(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<AdviceRequest>,
) -> ApiResult<Json<crate::ai::Advice>> {
    let city = find_city(&s.pool, &slug).await?;
    let question = req
        .question
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty());
    if question.is_some_and(|q| q.chars().count() > 300) {
        return Err(ApiError::BadRequest(
            "Вопрос слишком длинный (максимум 300 символов)".into(),
        ));
    }
    let profile = req.profile.unwrap_or(Profile::General);
    let now = an::now_hour();
    let hours = db::hours(
        &s.pool,
        Some(city.id),
        &an::shift(&now, -25),
        &an::shift(&now, 24),
    )
    .await?;
    let lang = req.lang.unwrap_or_default();
    let ctx = build_context(&city, &hours, &now, s.tz_offset, lang);
    let cache_key = question
        .is_none()
        .then(|| format!("{}:{profile:?}:{lang:?}:{now}", city.slug));
    Ok(Json(
        s.advisor
            .advise(
                &ctx,
                profile,
                question,
                cache_key,
                client_id(&headers).as_deref(),
            )
            .await,
    ))
}

pub fn build_context(city: &City, hours: &[Hour], now: &str, tz: i64, lang: Lang) -> AdviceContext {
    let cur = an::current(hours, now);
    let aqi_now = cur.and_then(an::aqi_of).map(f64::round);
    let window = an::best_window(hours, now, tz, 2);
    let (next_min, next_max) = next_24h_range(hours, now);
    AdviceContext {
        city: city_name(city, lang),
        local_time_now: an::local_time_label(now, tz),
        aqi_now,
        level_now: aqi_now.map(Level::from_aqi),
        level_label: aqi_now.map(|a| Level::from_aqi(a).label_in(lang).to_owned()),
        pm25_now: cur.and_then(|h| h.pm2_5).map(aqi::round1),
        pm10_now: cur.and_then(|h| h.pm10).map(aqi::round1),
        temperature_c: cur.and_then(|h| h.temperature),
        wind_kmh: cur.and_then(|h| h.wind_speed),
        aqi_change_24h: cur.and_then(|c| an::change_24h(hours, c)),
        pm25_avg_24h: an::avg_pm25(hours, &an::shift(now, -24), now),
        next_24h_aqi_min: next_min,
        next_24h_aqi_max: next_max,
        best_window_local: window.as_ref().map(|w| {
            format!(
                "{}–{}",
                an::local_time_label(&w.from, tz),
                an::local_time_label(&w.to, tz)
            )
        }),
        best_window_aqi: window.map(|w| w.avg_aqi),
        who_daily_pm25_limit: aqi::WHO_PM25_DAILY,
        lang,
    }
}

#[derive(Deserialize)]
struct ExportQuery {
    days: Option<i64>,
}

fn csv_cell(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// Raw hourly data for analysis in Excel / pandas. Up to 92 days, past hours only.
async fn export_csv(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<ExportQuery>,
) -> ApiResult<impl IntoResponse> {
    let city = find_city(&s.pool, &slug).await?;
    let days = q.days.unwrap_or(30);
    if !(1..=92).contains(&days) {
        return Err(ApiError::BadRequest("days должен быть от 1 до 92".into()));
    }
    let now = an::now_hour();
    let hours = db::hours(&s.pool, Some(city.id), &an::shift(&now, -days * 24), &now).await?;
    let mut csv =
        String::from("ts_utc,local_time,pm2_5,pm10,no2,so2,co,o3,us_aqi,temperature_c,wind_kmh\n");
    for h in &hours {
        let local = an::shift(&h.ts, s.tz_offset);
        let row = [
            h.ts.clone(),
            local,
            csv_cell(h.pm2_5),
            csv_cell(h.pm10),
            csv_cell(h.no2),
            csv_cell(h.so2),
            csv_cell(h.co),
            csv_cell(h.o3),
            csv_cell(an::aqi_of(h).map(f64::round)),
            csv_cell(h.temperature),
            csv_cell(h.wind_speed),
        ];
        csv.push_str(&row.join(","));
        csv.push('\n');
    }
    let filename = format!("taza-aua-{}-{}d.csv", city.slug, days);
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        csv,
    ))
}

#[derive(Deserialize)]
struct AccuracyQuery {
    city: Option<String>,
    days: Option<i64>,
}

struct CorrectionState {
    raw: Vec<an::LeadAccuracy>,
    adjusted: Vec<an::LeadAccuracy>,
    /// Factors the live forecast would use now (fitted on the last 30 days); only for one city.
    factors: Vec<forecast::LeadFactor>,
}

/// Raw vs corrected accuracy over the last `days` (walk-forward) plus the current factors.
async fn correction_state(
    pool: &SqlitePool,
    city_id: Option<i64>,
    days: i64,
    now: &str,
) -> sqlx::Result<CorrectionState> {
    // Past hours keep being refined for a while after they happen; compare only settled ones.
    let settled = an::shift(now, -2);
    let from = an::shift(now, -days * 24);
    // Extra history before the window so the walk-forward model has something to learn from.
    let history_from = an::shift(&from, -forecast::FIT_DAYS * 24);
    let all = db::forecast_pairs(pool, city_id, &history_from, &settled).await?;
    let in_window = |p: &db::ForecastPair| p.target_ts >= from;
    let raw: Vec<db::ForecastPair> = all.iter().filter(|p| in_window(p)).cloned().collect();
    let adjusted: Vec<db::ForecastPair> =
        forecast::walk_forward_corrected(&all, &db::FORECAST_LEADS)
            .into_iter()
            .filter(in_window)
            .collect();
    let fit_from = an::shift(now, -forecast::FIT_DAYS * 24);
    let factors = match city_id {
        Some(_) => forecast::fit(
            all.iter().filter(|p| p.target_ts >= fit_from),
            &db::FORECAST_LEADS,
        ),
        None => Vec::new(),
    };
    Ok(CorrectionState {
        raw: an::forecast_accuracy(&raw, &db::FORECAST_LEADS),
        adjusted: an::forecast_accuracy(&adjusted, &db::FORECAST_LEADS),
        factors,
    })
}

/// How good the forecast was: forecasts made 6/24/48/72 h ahead vs what was later observed —
/// both the raw CAMS forecast and the Taza Aua correction (evaluated walk-forward, no peeking).
async fn accuracy(
    State(s): State<AppState>,
    Query(q): Query<AccuracyQuery>,
) -> ApiResult<Json<Value>> {
    let days = q.days.unwrap_or(30);
    if !(1..=120).contains(&days) {
        return Err(ApiError::BadRequest("days должен быть от 1 до 120".into()));
    }
    let city = match q.city.as_deref() {
        Some(slug) => Some(find_city(&s.pool, slug).await?),
        None => None,
    };
    let state =
        correction_state(&s.pool, city.as_ref().map(|c| c.id), days, &an::now_hour()).await?;
    Ok(Json(json!({
        "city": city.as_ref().map(|c| c.slug.clone()),
        "days": days,
        "leads": state.raw,
        "adjusted": state.adjusted,
        "improvement": forecast::improvement(&state.raw, &state.adjusted),
        "correctionUsed": forecast::is_active(&state.factors) && forecast::helps(&state.raw, &state.adjusted),
        "factors": city.is_some().then_some(state.factors),
    })))
}

const OPENAPI: &str = include_str!("../openapi.json");

/// OpenAPI 3.1 description of this API (version taken from Cargo.toml).
async fn openapi() -> Json<Value> {
    let mut spec: Value =
        serde_json::from_str(OPENAPI).expect("openapi.json is valid JSON (checked by tests)");
    spec["info"]["version"] = json!(env!("CARGO_PKG_VERSION"));
    Json(spec)
}

/// Interactive documentation (Swagger UI). The spec URL is relative, so it works both directly
/// (`/api/docs`) and through the website proxy (`/api/backend/docs`).
async fn docs() -> axum::response::Html<&'static str> {
    axum::response::Html(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Taza Aua API</title>
  <link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5/swagger-ui.css">
  <style>body{margin:0} .topbar{display:none}</style>
</head>
<body>
  <div id="ui"></div>
  <script src="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5/swagger-ui-bundle.js"></script>
  <script>
    SwaggerUIBundle({ url: "openapi.json", dom_id: "#ui", deepLinking: true, tryItOutEnabled: true });
  </script>
</body>
</html>"##,
    )
}

/// Weekly report for a city: numbers for the last 7 days vs the 7 before, plus an AI-written summary.
async fn weekly_report(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<LangQuery>,
) -> ApiResult<Json<Value>> {
    let city = find_city(&s.pool, &slug).await?;
    let lang = q.lang.unwrap_or_default();
    let report = crate::weekly::compute(&s.pool, &city, s.tz_offset).await?;
    let rules = crate::weekly::rules_text(&report, lang);
    let text = if report.this_week.avg_aqi.is_some() {
        let data = crate::weekly::ai_data(&city_name(&city, lang), &report).to_string();
        // One AI text per city, language and week.
        let key = format!("weekly:{}:{lang:?}:{}", city.slug, report.this_week.to);
        s.advisor
            .summarize(crate::ai::WEEKLY_PROMPT, &data, rules, key, lang)
            .await
    } else {
        crate::ai::Advice::rules(rules)
    };
    Ok(Json(
        json!({ "city": city.slug, "report": report, "summary": text }),
    ))
}

/// Prometheus metrics. Not exposed through the website proxy — scrape the backend directly.
async fn metrics_endpoint(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    use std::fmt::Write;
    let now = an::now_hour();
    let mut extra = String::new();
    let latest = db::latest_observation(&s.pool, &now).await?;
    if let Some(age) = latest.as_deref().and_then(an::age_minutes) {
        let _ = writeln!(
            extra,
            "# HELP taza_aua_data_age_minutes Age of the newest observed hour."
        );
        let _ = writeln!(extra, "# TYPE taza_aua_data_age_minutes gauge");
        let _ = writeln!(extra, "taza_aua_data_age_minutes {age}");
    }
    let _ = writeln!(extra, "# TYPE taza_aua_stored_hours gauge");
    let _ = writeln!(
        extra,
        "taza_aua_stored_hours {}",
        db::total_hours(&s.pool).await?
    );
    let subs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tg_subscriptions")
        .fetch_one(&s.pool)
        .await?;
    let _ = writeln!(extra, "# TYPE taza_aua_telegram_subscriptions gauge");
    let _ = writeln!(extra, "taza_aua_telegram_subscriptions {subs}");
    let _ = writeln!(extra, "# HELP taza_aua_city_aqi Current US AQI per city.");
    let _ = writeln!(extra, "# TYPE taza_aua_city_aqi gauge");
    for card in city_cards(&s.pool, &now).await? {
        if let Some(cur) = card.current {
            let _ = writeln!(
                extra,
                "taza_aua_city_aqi{{city=\"{}\"}} {}",
                crate::metrics::label(&card.city.slug),
                cur.aqi
            );
        }
    }
    Ok((
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        crate::metrics::METRICS.render(&extra),
    ))
}
