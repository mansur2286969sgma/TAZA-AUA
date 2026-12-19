//! End-to-end tests of the HTTP API on an in-memory database (no network needed).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use taza_aua_backend::ai::Advisor;
use taza_aua_backend::analysis::{now_hour, shift};
use taza_aua_backend::api::{AppState, router};
use taza_aua_backend::db;
use taza_aua_backend::openmeteo::HourRow;
use tower::ServiceExt;

async fn app() -> axum::Router {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    let rows: Vec<HourRow> = (-48..48)
        .map(|i| HourRow {
            ts: shift(&now, i),
            pm2_5: Some(20.0 + (i.rem_euclid(24)) as f64),
            us_aqi: Some(60.0 + (i.rem_euclid(24)) as f64),
            ..Default::default()
        })
        .collect();
    db::upsert_hours(&pool, 4, &rows).await.unwrap(); // Karaganda
    router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    })
}

async fn raw(app: axum::Router, uri: &str) -> (StatusCode, String, String) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let disposition = response
        .headers()
        .get("content-disposition")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        disposition,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

async fn call(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map(|b| Body::from(b.to_owned())).unwrap_or_default())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn lists_all_cities_with_current_data_for_seeded_one() {
    let (status, body) = call(app().await, "GET", "/api/cities", None).await;
    assert_eq!(status, StatusCode::OK);
    let cities = body.as_array().unwrap();
    assert_eq!(cities.len(), 18);
    let kar = cities.iter().find(|c| c["slug"] == "karaganda").unwrap();
    assert!(kar["current"]["aqi"].as_f64().unwrap() >= 60.0);
    assert!(kar["pm25Avg24h"].is_number());
    let ast = cities.iter().find(|c| c["slug"] == "astana").unwrap();
    assert!(ast["current"].is_null());
}

#[tokio::test]
async fn city_detail_has_series_forecast_and_window() {
    let (status, body) = call(app().await, "GET", "/api/cities/karaganda", None).await;
    assert_eq!(status, StatusCode::OK);
    let series = body["series"].as_array().unwrap();
    assert!(series.iter().any(|p| p["forecast"] == true));
    assert!(series.iter().any(|p| p["forecast"] == false));
    assert_eq!(body["hourlyProfile"].as_array().unwrap().len(), 24);
    let heatmap = body["heatmap"].as_array().unwrap();
    assert!(heatmap.len() >= 2);
    assert_eq!(heatmap[0]["hours"].as_array().unwrap().len(), 24);
    assert!(body["bestWindow"]["from"].is_string());
}

#[tokio::test]
async fn unknown_city_is_404() {
    let (status, body) = call(app().await, "GET", "/api/cities/atlantis", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].as_str().unwrap().contains("atlantis"));
}

#[tokio::test]
async fn ranking_validates_period() {
    let (status, body) = call(app().await, "GET", "/api/ranking?period=24h", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["items"][0]["slug"], "karaganda");
    let (status, _) = call(app().await, "GET", "/api/ranking?period=1y", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn advice_falls_back_to_rules_without_ai() {
    let (status, body) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(r#"{"profile":"child","question":"Можно гулять?"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["source"], "rules");
    assert!(body["text"].as_str().unwrap().contains("Караганда"));

    let long = "а".repeat(301);
    let (status, _) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(&format!(r#"{{"question":"{long}"}}"#)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn exports_past_hours_as_csv() {
    let (status, disposition, body) =
        raw(app().await, "/api/cities/karaganda/export.csv?days=1").await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.contains("taza-aua-karaganda-1d.csv"));
    let mut lines = body.lines();
    assert!(lines.next().unwrap().starts_with("ts_utc,local_time,pm2_5"));
    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), 25, "24 hours back + current hour, no forecast");
    assert_eq!(rows[0].split(',').count(), 11);

    let (status, _, _) = raw(app().await, "/api/cities/karaganda/export.csv?days=500").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn digest_without_ai_uses_rules() {
    let (status, body) = call(app().await, "GET", "/api/digest", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["source"], "rules");
    let text = body["text"].as_str().unwrap();
    assert!(text.contains("Караганда"), "{text}");
    assert!(text.contains("из 1 городов"), "{text}");
}

#[test]
fn digest_rules_mentions_worst_best_and_jump() {
    let rows = vec![
        ("Темиртау".to_owned(), 180.0, Some(45.0)),
        ("Атырау".to_owned(), 40.0, Some(-5.0)),
        ("Астана".to_owned(), 120.0, None),
    ];
    let text = taza_aua_backend::api::digest_rules(&rows, taza_aua_backend::lang::Lang::Ru);
    assert!(text.contains("Темиртау: AQI 180"));
    assert!(text.contains("Атырау: AQI 40"));
    assert!(text.contains("в 2 из 3 городов"));
    assert!(text.contains("+45 AQI"));
}

#[tokio::test]
async fn english_digest_and_advice() {
    let (_, body) = call(app().await, "GET", "/api/digest?lang=en", None).await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("The worst air is in Karaganda"),
        "{body}"
    );
    let (_, body) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(r#"{"profile":"elderly","lang":"en"}"#),
    )
    .await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("Right now in Karaganda"),
        "{body}"
    );
    let (_, body) = call(app().await, "GET", "/api/ranking?period=24h", None).await;
    assert_eq!(body["items"][0]["regionEn"], "Karaganda Region");
}

#[tokio::test]
async fn status_reports_fresh_data() {
    let (status, body) = call(app().await, "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["freshness"]["stale"], false, "{body}");
    assert!(body["freshness"]["ageMinutes"].as_i64().unwrap() < 60);
    assert_eq!(body["ai"]["enabled"], false);
}

#[tokio::test]
async fn status_is_stale_without_data() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let app = router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    });
    let (_, body) = call(app, "GET", "/api/status", None).await;
    assert_eq!(body["freshness"]["stale"], true);
    assert!(body["freshness"]["latestObservation"].is_null());
}

#[tokio::test]
async fn collector_order_starts_with_cities_without_data() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    let row = |ts: String| HourRow {
        ts,
        pm2_5: Some(10.0),
        ..Default::default()
    };
    // Astana (id 1) fresh, Almaty (id 2) old, everything else empty.
    db::upsert_hours(&pool, 1, &[row(now.clone())])
        .await
        .unwrap();
    db::upsert_hours(&pool, 2, &[row(shift(&now, -48))])
        .await
        .unwrap();
    let order: Vec<String> = db::cities_by_staleness(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.slug)
        .collect();
    assert_eq!(order.len(), 18);
    assert!(
        !order[..16].contains(&"astana".to_owned()) && !order[..16].contains(&"almaty".to_owned())
    );
    assert_eq!(&order[16..], ["almaty", "astana"]);
}

#[tokio::test]
async fn accuracy_compares_old_forecasts_with_observations() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    // A forecast issued 30 h ago for 6 h ahead (target: 24 h ago)…
    let issued = shift(&now, -30);
    let target = shift(&issued, 6);
    let forecast = HourRow {
        ts: target.clone(),
        pm2_5: Some(50.0),
        us_aqi: Some(140.0),
        ..Default::default()
    };
    db::record_forecasts(&pool, 4, &issued, std::slice::from_ref(&forecast))
        .await
        .unwrap();
    // …and what actually happened at that hour.
    let actual = HourRow {
        ts: target,
        pm2_5: Some(40.0),
        us_aqi: Some(120.0),
        ..Default::default()
    };
    db::upsert_hours(&pool, 4, &[actual]).await.unwrap();

    let app = router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    });
    let (status, body) = call(app.clone(), "GET", "/api/accuracy?city=karaganda", None).await;
    assert_eq!(status, StatusCode::OK);
    let lead6 = &body["leads"][0];
    assert_eq!(lead6["leadHours"], 6);
    assert_eq!(lead6["samples"], 1);
    assert_eq!(lead6["maeAqi"], 20.0);
    assert_eq!(lead6["maePm25"], 10.0);
    assert_eq!(lead6["biasAqi"], 20.0);
    assert_eq!(
        lead6["categoryHit"], 1.0,
        "both 'unhealthy for sensitive groups'"
    );
    assert_eq!(body["leads"][1]["samples"], 0);
    assert_eq!(body["correctionUsed"], false, "one sample is not evidence");

    let (status, _) = call(app.clone(), "GET", "/api/accuracy?days=0", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(app, "GET", "/api/accuracy?city=atlantis", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn record_forecasts_keeps_the_first_snapshot_per_hour() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    let at = |lead: i64, aqi: f64| HourRow {
        ts: shift(&now, lead),
        us_aqi: Some(aqi),
        pm2_5: Some(aqi / 3.0),
        ..Default::default()
    };
    db::record_forecasts(&pool, 1, &now, &[at(6, 100.0), at(24, 110.0), at(5, 1.0)])
        .await
        .unwrap();
    db::record_forecasts(&pool, 1, &now, &[at(6, 999.0)])
        .await
        .unwrap();
    let rows: Vec<(i64, f64)> =
        sqlx::query_as("SELECT lead_hours, us_aqi FROM forecast_issues ORDER BY lead_hours")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![(6, 100.0), (24, 110.0)],
        "only tracked leads, first value wins"
    );
    assert_eq!(
        db::prune_forecasts(&pool, &shift(&now, 121 * 24))
            .await
            .unwrap(),
        2
    );
}

#[tokio::test]
async fn smart_forecast_learns_bias_and_adjusts_future_points() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    // 10 days in which CAMS underestimated Karaganda by 25% at every lead.
    for back in 1..=(10 * 24) {
        let issued = shift(&now, -back - 72);
        let mut forecasts = Vec::new();
        for lead in [6, 24, 48, 72] {
            let target = shift(&issued, lead);
            // The truth depends only on the target hour (one actual value per hour).
            let hour: f64 = target[11..13].parse().unwrap();
            let truth = 100.0 + (hour % 7.0) * 10.0;
            forecasts.push(HourRow {
                ts: target.clone(),
                us_aqi: Some(truth * 0.75),
                pm2_5: Some(truth * 0.25),
                ..Default::default()
            });
            db::upsert_hours(
                &pool,
                4,
                &[HourRow {
                    ts: target,
                    us_aqi: Some(truth),
                    pm2_5: Some(truth / 3.0),
                    ..Default::default()
                }],
            )
            .await
            .unwrap();
        }
        db::record_forecasts(&pool, 4, &issued, &forecasts)
            .await
            .unwrap();
    }
    // Current forecast for the next day.
    let future: Vec<HourRow> = (1..=24)
        .map(|i| HourRow {
            ts: shift(&now, i),
            us_aqi: Some(80.0),
            pm2_5: Some(25.0),
            ..Default::default()
        })
        .collect();
    db::upsert_hours(&pool, 4, &future).await.unwrap();

    let app = router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    });

    let (_, body) = call(
        app.clone(),
        "GET",
        "/api/accuracy?city=karaganda&days=7",
        None,
    )
    .await;
    let raw = body["leads"][1]["maeAqi"].as_f64().unwrap();
    let adjusted = body["adjusted"][1]["maeAqi"].as_f64().unwrap();
    assert!(adjusted < raw / 2.0, "24 h: raw {raw}, adjusted {adjusted}");
    assert_eq!(body["correctionUsed"], true);
    assert!(
        body["improvement"].as_f64().unwrap() < -0.5,
        "{}",
        body["improvement"]
    );
    let f24 = body["factors"][1]["aqi"].as_f64().unwrap();
    assert!(
        (1.25..1.34).contains(&f24),
        "factor ≈ 1/0.75 = 1.33, slightly shrunk: {f24}"
    );

    let (_, detail) = call(app, "GET", "/api/cities/karaganda", None).await;
    let next = detail["series"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["forecast"] == true)
        .unwrap();
    assert_eq!(next["aqi"], 80.0);
    let adj = next["aqiAdjusted"].as_f64().unwrap();
    assert!(
        adj > 80.0 && adj < 90.0,
        "1 h ahead: small correction, got {adj}"
    );
    let past = detail["series"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["forecast"] == false)
        .unwrap();
    assert!(
        past.get("aqiAdjusted").is_none(),
        "only forecasts are adjusted"
    );
}

#[tokio::test]
async fn kazakh_digest_advice_and_names() {
    let (_, body) = call(app().await, "GET", "/api/digest?lang=kk", None).await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("Ауасы ең ластанған қала — Қарағанды"),
        "{body}"
    );
    let (_, body) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(r#"{"profile":"sport","lang":"kk"}"#),
    )
    .await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("Қарағанды қаласында қазір"),
        "{body}"
    );
    let (_, body) = call(app().await, "GET", "/api/cities/karaganda", None).await;
    assert_eq!(body["city"]["nameKk"], "Қарағанды");
    assert_eq!(body["city"]["regionKk"], "Қарағанды облысы");
    let (_, body) = call(app().await, "GET", "/api/ranking?period=24h", None).await;
    assert_eq!(body["items"][0]["nameKk"], "Қарағанды");
}

#[tokio::test]
async fn weekly_report_compares_two_weeks() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    // 15 days back: the older week clean, the last 7 days smoggy.
    let rows: Vec<HourRow> = (1..=15 * 24)
        .map(|i| {
            let aqi = if i > 8 * 24 { 50.0 } else { 170.0 };
            HourRow {
                ts: shift(&now, -i),
                us_aqi: Some(aqi),
                pm2_5: Some(aqi / 3.0),
                ..Default::default()
            }
        })
        .collect();
    db::upsert_hours(&pool, 4, &rows).await.unwrap();
    let app = router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    });

    let (status, body) = call(app.clone(), "GET", "/api/cities/karaganda/weekly", None).await;
    assert_eq!(status, StatusCode::OK);
    let report = &body["report"];
    assert_eq!(report["thisWeek"]["daysWithData"], 7, "{report}");
    assert!(report["pm25ChangePct"].as_i64().unwrap() > 100, "{report}");
    assert!(report["thisWeek"]["smogHours"].as_i64().unwrap() > 100);
    assert_eq!(body["summary"]["source"], "rules");
    assert!(
        body["summary"]["text"]
            .as_str()
            .unwrap()
            .contains("грязнее"),
        "{body}"
    );

    let (_, body) = call(app, "GET", "/api/cities/karaganda/weekly?lang=kk", None).await;
    assert!(
        body["summary"]["text"]
            .as_str()
            .unwrap()
            .contains("ластанды"),
        "{body}"
    );
}

#[tokio::test]
async fn prometheus_metrics() {
    let svc = app().await;
    let _ = call(svc.clone(), "GET", "/api/cities/karaganda", None).await;
    let _ = call(svc.clone(), "GET", "/api/cities/almaty", None).await;
    let response = svc
        .oneshot(
            Request::builder()
                .uri("/api/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        response.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/plain")
    );
    let text = String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(text.contains("taza_aua_build_info{version=\""), "{text}");
    assert!(
        text.contains("taza_aua_city_aqi{city=\"karaganda\"}"),
        "{text}"
    );
    assert!(text.contains("taza_aua_stored_hours 96"), "{text}");
    // One series per route template, not per city URL.
    assert!(
        text.contains("route=\"/api/cities/{slug}\",method=\"GET\",status=\"2xx\""),
        "{text}"
    );
    assert!(!text.contains("route=\"/api/cities/karaganda\""));
    let (_, status) = call(app().await, "GET", "/api/status", None).await;
    assert!(status["uptimeSeconds"].is_number() && status["version"].is_string());
}
