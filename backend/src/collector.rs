//! Background job: pulls fresh data for every city once per interval.

use std::time::Duration;

use sqlx::SqlitePool;

use crate::analysis::now_hour;
use crate::db::{self, CollectorRun};
use crate::openmeteo::OpenMeteo;

/// On the first run (or after a long downtime) grab the maximum history Open-Meteo gives.
const BACKFILL_DAYS: u32 = 92;
const REGULAR_PAST_DAYS: u32 = 2;
const FORECAST_DAYS: u32 = 4;

pub async fn run_once(pool: &SqlitePool, source: &OpenMeteo) -> anyhow::Result<CollectorRun> {
    let started_at = chrono::Utc::now().to_rfc3339();
    let now = now_hour();
    let cities = db::cities(pool).await?;
    let (mut ok, mut failed, mut last_error) = (0, 0, None);

    for city in &cities {
        let known = db::observed_hours_count(pool, city.id, &now).await?;
        let past_days = if known < 24 * 14 {
            BACKFILL_DAYS
        } else {
            REGULAR_PAST_DAYS
        };
        match source
            .fetch(city.lat, city.lon, past_days, FORECAST_DAYS)
            .await
        {
            Ok(rows) => {
                db::upsert_hours(pool, city.id, &rows).await?;
                tracing::info!(city = %city.slug, rows = rows.len(), past_days, "collected");
                ok += 1;
            }
            Err(e) => {
                tracing::warn!(city = %city.slug, "collect failed: {e:#}");
                last_error = Some(format!("{}: {e:#}", city.slug));
                failed += 1;
            }
        }
        // Be polite to the free API.
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    let run = CollectorRun {
        started_at,
        finished_at: chrono::Utc::now().to_rfc3339(),
        ok_cities: ok,
        failed_cities: failed,
        error: last_error,
    };
    db::record_run(pool, &run).await?;
    Ok(run)
}

pub fn spawn(pool: SqlitePool, source: OpenMeteo, interval_min: u64) {
    tokio::spawn(async move {
        loop {
            match run_once(&pool, &source).await {
                Ok(run) => tracing::info!(
                    ok = run.ok_cities,
                    failed = run.failed_cities,
                    "collector run finished"
                ),
                Err(e) => tracing::error!("collector run crashed: {e:#}"),
            }
            tokio::time::sleep(Duration::from_secs(interval_min * 60)).await;
        }
    });
}
