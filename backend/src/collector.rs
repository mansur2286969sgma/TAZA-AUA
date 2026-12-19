//! Background job: pulls fresh data for every city once per interval.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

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
    let cities = db::cities_by_staleness(pool).await?;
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
                db::record_forecasts(pool, city.id, &now, &rows).await?;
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

    let pruned = db::prune_forecasts(pool, &now).await?;
    if pruned > 0 {
        tracing::info!(pruned, "old forecast snapshots removed");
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

/// After a run where every city failed (network down, API outage) try again sooner.
const RETRY_AFTER_FAILURE_MIN: u64 = 5;

pub fn next_delay_min(run: Option<&CollectorRun>, interval_min: u64) -> u64 {
    match run {
        Some(r) if r.ok_cities > 0 => interval_min,
        _ => RETRY_AFTER_FAILURE_MIN.min(interval_min),
    }
}

/// `collected` is notified after every run that updated at least one city (wakes the alert loop).
pub fn spawn(
    pool: SqlitePool,
    source: OpenMeteo,
    interval_min: u64,
    collected: Option<Arc<Notify>>,
) {
    tokio::spawn(async move {
        loop {
            let run = match run_once(&pool, &source).await {
                Ok(run) => {
                    tracing::info!(
                        ok = run.ok_cities,
                        failed = run.failed_cities,
                        "collector run finished"
                    );
                    Some(run)
                }
                Err(e) => {
                    tracing::error!("collector run crashed: {e:#}");
                    None
                }
            };
            if let (Some(notify), Some(r)) = (&collected, &run)
                && r.ok_cities > 0
            {
                notify.notify_one();
            }
            let delay = next_delay_min(run.as_ref(), interval_min);
            if delay < interval_min {
                tracing::warn!("no city was updated — retrying in {delay} min");
            }
            tokio::time::sleep(Duration::from_secs(delay * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ok: i64) -> CollectorRun {
        CollectorRun {
            started_at: String::new(),
            finished_at: String::new(),
            ok_cities: ok,
            failed_cities: 18 - ok,
            error: None,
        }
    }

    #[test]
    fn retries_sooner_only_when_everything_failed() {
        assert_eq!(next_delay_min(Some(&run(18)), 60), 60);
        assert_eq!(next_delay_min(Some(&run(1)), 60), 60);
        assert_eq!(next_delay_min(Some(&run(0)), 60), 5);
        assert_eq!(next_delay_min(None, 60), 5);
        assert_eq!(next_delay_min(None, 3), 3);
    }
}
