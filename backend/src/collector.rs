//! Background job: pulls fresh data for every city once per interval.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

use sqlx::SqlitePool;

use crate::analysis::{now_hour, parse_ts};
use crate::db::{self, CollectorRun};
use crate::openmeteo::OpenMeteo;

/// On the first run (or after a long downtime) grab the maximum history Open-Meteo gives.
const BACKFILL_DAYS: u32 = 92;
const REGULAR_PAST_DAYS: u32 = 2;
const FORECAST_DAYS: u32 = 4;

/// How many days of history to request for a city.
/// - little data yet → full backfill;
/// - normally → 2 days (past hours keep being refined by the model);
/// - after downtime → as many days as were missed, so history has no holes.
pub fn past_days_needed(known_hours: i64, last_collected_at: Option<&str>, now: &str) -> u32 {
    if known_hours < 24 * 14 {
        return BACKFILL_DAYS;
    }
    let missed_hours = match last_collected_at.and_then(parse_ts).zip(parse_ts(now)) {
        Some((last, now)) => (now - last).num_hours(),
        // Database from before this field existed: be generous once.
        None => 7 * 24,
    };
    let days = (missed_hours + 23) / 24 + 1;
    (days.clamp(REGULAR_PAST_DAYS as i64, BACKFILL_DAYS as i64)) as u32
}

pub async fn run_once(pool: &SqlitePool, source: &OpenMeteo) -> anyhow::Result<CollectorRun> {
    let started_at = chrono::Utc::now().to_rfc3339();
    let now = now_hour();
    let cities = db::cities_by_staleness(pool).await?;
    let (mut ok, mut failed, mut last_error) = (0, 0, None);

    for city in &cities {
        let known = db::observed_hours_count(pool, city.id, &now).await?;
        let past_days = past_days_needed(known, city.last_collected_at.as_deref(), &now);
        match source
            .fetch(city.lat, city.lon, past_days, FORECAST_DAYS)
            .await
        {
            Ok(rows) => {
                db::upsert_hours(pool, city.id, &rows).await?;
                db::record_forecasts(pool, city.id, &now, &rows).await?;
                db::mark_collected(pool, city.id, &now).await?;
                tracing::info!(city = %city.slug, rows = rows.len(), past_days, "collected");
                crate::metrics::METRICS.inc("taza_aua_collector_city_fetches_total", "ok");
                ok += 1;
            }
            Err(e) => {
                tracing::warn!(city = %city.slug, "collect failed: {e:#}");
                last_error = Some(format!("{}: {e:#}", city.slug));
                crate::metrics::METRICS.inc("taza_aua_collector_city_fetches_total", "failed");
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
            if run.as_ref().is_some_and(|r| r.ok_cities > 0) {
                crate::metrics::METRICS.collect_succeeded();
                if let Some(notify) = &collected {
                    notify.notify_one();
                }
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
    fn requests_as_much_history_as_was_missed() {
        let now = "2026-12-19T12:00";
        assert_eq!(
            past_days_needed(10, None, now),
            92,
            "new city → full backfill"
        );
        assert_eq!(
            past_days_needed(5000, Some("2026-12-19T11:00"), now),
            2,
            "normal hourly run"
        );
        assert_eq!(
            past_days_needed(5000, Some("2026-12-17T12:00"), now),
            3,
            "2 days down"
        );
        assert_eq!(
            past_days_needed(5000, Some("2026-12-14T08:00"), now),
            7,
            "5 days 4 hours down"
        );
        assert_eq!(
            past_days_needed(5000, Some("2026-01-01T00:00"), now),
            92,
            "capped by the API limit"
        );
        assert_eq!(
            past_days_needed(5000, None, now),
            8,
            "legacy database without the stamp"
        );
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
