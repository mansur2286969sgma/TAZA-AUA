use std::str::FromStr;

use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{FromRow, SqlitePool};

use crate::openmeteo::HourRow;

#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct City {
    #[serde(skip)]
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub name_en: String,
    pub region: String,
    pub region_en: String,
    pub name_kk: String,
    pub region_kk: String,
    pub lat: f64,
    pub lon: f64,
    pub population: i64,
    #[serde(skip)]
    pub last_collected_at: Option<String>,
}

#[derive(Debug, Clone, FromRow, Default)]
pub struct Hour {
    pub city_id: i64,
    pub ts: String,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub no2: Option<f64>,
    pub so2: Option<f64>,
    pub co: Option<f64>,
    pub o3: Option<f64>,
    pub us_aqi: Option<f64>,
    pub temperature: Option<f64>,
    pub wind_speed: Option<f64>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectorRun {
    pub started_at: String,
    pub finished_at: String,
    pub ok_cities: i64,
    pub failed_cities: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct RankingRow {
    pub city_id: i64,
    pub avg_pm25: Option<f64>,
    pub avg_aqi: Option<f64>,
    pub max_aqi: Option<f64>,
    pub hours: i64,
}

pub async fn connect(url: &str) -> anyhow::Result<SqlitePool> {
    if let Some(path) = url
        .strip_prefix("sqlite://")
        .map(|p| p.split('?').next().unwrap_or(p))
        && let Some(parent) = std::path::Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub async fn cities(pool: &SqlitePool) -> sqlx::Result<Vec<City>> {
    sqlx::query_as("SELECT * FROM cities ORDER BY population DESC")
        .fetch_all(pool)
        .await
}

/// Cities with no data first, then the ones updated longest ago — so an interrupted
/// collector run (restart, deploy) never starves the same cities at the end of the list.
pub async fn cities_by_staleness(pool: &SqlitePool) -> sqlx::Result<Vec<City>> {
    sqlx::query_as(
        "SELECT c.* FROM cities c LEFT JOIN hourly h ON h.city_id = c.id
         GROUP BY c.id
         ORDER BY MAX(h.ts) IS NOT NULL, MAX(h.ts), c.population DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn city_by_slug(pool: &SqlitePool, slug: &str) -> sqlx::Result<Option<City>> {
    sqlx::query_as("SELECT * FROM cities WHERE slug = ?")
        .bind(slug)
        .fetch_optional(pool)
        .await
}

/// Hours for one city (or all cities when `city_id` is None) within `[from, to]`, sorted by time.
pub async fn hours(
    pool: &SqlitePool,
    city_id: Option<i64>,
    from: &str,
    to: &str,
) -> sqlx::Result<Vec<Hour>> {
    sqlx::query_as(
        "SELECT * FROM hourly
         WHERE (?1 IS NULL OR city_id = ?1) AND ts >= ?2 AND ts <= ?3
         ORDER BY city_id, ts",
    )
    .bind(city_id)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
}

pub async fn mark_collected(pool: &SqlitePool, city_id: i64, now: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE cities SET last_collected_at = ? WHERE id = ?")
        .bind(now)
        .bind(city_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn observed_hours_count(pool: &SqlitePool, city_id: i64, now: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM hourly WHERE city_id = ? AND ts <= ?")
        .bind(city_id)
        .bind(now)
        .fetch_one(pool)
        .await
}

/// Newest past hour that has pollutant data, across all cities.
pub async fn latest_observation(pool: &SqlitePool, now: &str) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT MAX(ts) FROM hourly WHERE ts <= ? AND (pm2_5 IS NOT NULL OR us_aqi IS NOT NULL)",
    )
    .bind(now)
    .fetch_one(pool)
    .await
}

pub async fn total_hours(pool: &SqlitePool) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM hourly")
        .fetch_one(pool)
        .await
}

pub async fn upsert_hours(pool: &SqlitePool, city_id: i64, rows: &[HourRow]) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    for r in rows {
        sqlx::query(
            "INSERT INTO hourly (city_id, ts, pm2_5, pm10, no2, so2, co, o3, us_aqi, temperature, wind_speed)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(city_id, ts) DO UPDATE SET
               pm2_5 = excluded.pm2_5, pm10 = excluded.pm10, no2 = excluded.no2, so2 = excluded.so2,
               co = excluded.co, o3 = excluded.o3, us_aqi = excluded.us_aqi,
               temperature = COALESCE(excluded.temperature, hourly.temperature),
               wind_speed = COALESCE(excluded.wind_speed, hourly.wind_speed)",
        )
        .bind(city_id)
        .bind(&r.ts)
        .bind(r.pm2_5)
        .bind(r.pm10)
        .bind(r.no2)
        .bind(r.so2)
        .bind(r.co)
        .bind(r.o3)
        .bind(r.us_aqi)
        .bind(r.temperature)
        .bind(r.wind_speed)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

/// Forecast leads (hours ahead) whose accuracy we track.
pub const FORECAST_LEADS: [i64; 4] = [6, 24, 48, 72];
const FORECAST_KEEP_DAYS: i64 = 120;

/// Saves what the forecast says for `now + lead` (first forecast issued in an hour wins).
pub async fn record_forecasts(
    pool: &SqlitePool,
    city_id: i64,
    now: &str,
    rows: &[HourRow],
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    for lead in FORECAST_LEADS {
        let target = crate::analysis::shift(now, lead);
        let Some(row) = rows.iter().find(|r| r.ts == target) else {
            continue;
        };
        if row.pm2_5.is_none() && row.us_aqi.is_none() {
            continue;
        }
        sqlx::query(
            "INSERT OR IGNORE INTO forecast_issues (city_id, issued_at, target_ts, lead_hours, pm2_5, us_aqi)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(city_id)
        .bind(now)
        .bind(&target)
        .bind(lead)
        .bind(row.pm2_5)
        .bind(row.us_aqi)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

pub async fn prune_forecasts(pool: &SqlitePool, now: &str) -> sqlx::Result<u64> {
    let cutoff = crate::analysis::shift(now, -FORECAST_KEEP_DAYS * 24);
    Ok(
        sqlx::query("DELETE FROM forecast_issues WHERE issued_at < ?")
            .bind(cutoff)
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

#[derive(Debug, Clone, Default, FromRow)]
pub struct ForecastPair {
    pub city_id: i64,
    pub issued_at: String,
    pub target_ts: String,
    pub lead_hours: i64,
    pub forecast_pm25: Option<f64>,
    pub forecast_aqi: Option<f64>,
    pub actual_pm25: Option<f64>,
    pub actual_aqi: Option<f64>,
}

/// Forecasts whose target hour is in `[from, settled]`, joined with what was observed.
pub async fn forecast_pairs(
    pool: &SqlitePool,
    city_id: Option<i64>,
    from: &str,
    settled: &str,
) -> sqlx::Result<Vec<ForecastPair>> {
    sqlx::query_as(
        "SELECT f.city_id, f.issued_at, f.target_ts, f.lead_hours, f.pm2_5 AS forecast_pm25, f.us_aqi AS forecast_aqi,
                h.pm2_5 AS actual_pm25, h.us_aqi AS actual_aqi
         FROM forecast_issues f
         JOIN hourly h ON h.city_id = f.city_id AND h.ts = f.target_ts
         WHERE (?1 IS NULL OR f.city_id = ?1) AND f.target_ts >= ?2 AND f.target_ts <= ?3",
    )
    .bind(city_id)
    .bind(from)
    .bind(settled)
    .fetch_all(pool)
    .await
}

pub async fn record_run(pool: &SqlitePool, run: &CollectorRun) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO collector_runs (started_at, finished_at, ok_cities, failed_cities, error)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&run.started_at)
    .bind(&run.finished_at)
    .bind(run.ok_cities)
    .bind(run.failed_cities)
    .bind(&run.error)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn last_run(pool: &SqlitePool) -> sqlx::Result<Option<CollectorRun>> {
    sqlx::query_as(
        "SELECT started_at, finished_at, ok_cities, failed_cities, error
         FROM collector_runs ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn ranking(pool: &SqlitePool, from: &str, to: &str) -> sqlx::Result<Vec<RankingRow>> {
    sqlx::query_as(
        "SELECT city_id, AVG(pm2_5) AS avg_pm25, AVG(us_aqi) AS avg_aqi, MAX(us_aqi) AS max_aqi,
                COUNT(*) AS hours
         FROM hourly WHERE ts >= ? AND ts <= ?
         GROUP BY city_id",
    )
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
}
