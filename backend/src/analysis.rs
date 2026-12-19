//! Pure functions that turn raw hourly rows into what the UI and the AI need.
//! Timestamps are UTC strings "YYYY-MM-DDTHH:MM", so they sort and compare as text.

use chrono::{Duration, NaiveDateTime, Timelike, Utc};
use serde::Serialize;

use crate::aqi::{self, Category, Level};
use crate::db::Hour;

const TS_FORMAT: &str = "%Y-%m-%dT%H:%M";

pub fn now_hour() -> String {
    Utc::now().naive_utc().format("%Y-%m-%dT%H:00").to_string()
}

pub fn parse_ts(ts: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(ts, TS_FORMAT).ok()
}

pub fn shift(ts: &str, hours: i64) -> String {
    parse_ts(ts)
        .map(|t| (t + Duration::hours(hours)).format(TS_FORMAT).to_string())
        .unwrap_or_else(|| ts.to_owned())
}

fn local_hour(ts: &str, tz_offset: i64) -> Option<u32> {
    parse_ts(ts).map(|t| (t + Duration::hours(tz_offset)).hour())
}

fn local_date(ts: &str, tz_offset: i64) -> Option<String> {
    parse_ts(ts).map(|t| {
        (t + Duration::hours(tz_offset))
            .format("%Y-%m-%d")
            .to_string()
    })
}

/// "19:00" in local time.
pub fn local_time_label(ts: &str, tz_offset: i64) -> String {
    parse_ts(ts)
        .map(|t| (t + Duration::hours(tz_offset)).format("%H:%M").to_string())
        .unwrap_or_else(|| ts.to_owned())
}

/// Minutes between an hourly timestamp and the current UTC time.
pub fn age_minutes(ts: &str) -> Option<i64> {
    parse_ts(ts).map(|t| (Utc::now().naive_utc() - t).num_minutes())
}

/// Data older than this is shown as stale in the UI.
pub const STALE_AFTER_MIN: i64 = 180;

pub fn aqi_of(h: &Hour) -> Option<f64> {
    h.us_aqi.or_else(|| h.pm2_5.map(aqi::aqi_from_pm25))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub ts: String,
    pub aqi: f64,
    pub category: Category,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
    pub no2: Option<f64>,
    pub so2: Option<f64>,
    pub co: Option<f64>,
    pub o3: Option<f64>,
    pub temperature: Option<f64>,
    pub wind_speed: Option<f64>,
}

pub fn snapshot(h: &Hour) -> Option<Snapshot> {
    let aqi = aqi_of(h)?;
    Some(Snapshot {
        ts: h.ts.clone(),
        aqi: aqi.round(),
        category: Level::from_aqi(aqi).category(),
        pm25: h.pm2_5.map(aqi::round1),
        pm10: h.pm10.map(aqi::round1),
        no2: h.no2.map(aqi::round1),
        so2: h.so2.map(aqi::round1),
        co: h.co.map(|v| v.round()),
        o3: h.o3.map(aqi::round1),
        temperature: h.temperature.map(aqi::round1),
        wind_speed: h.wind_speed.map(aqi::round1),
    })
}

/// Latest hour at or before `now` that has data. `hours` must be sorted by ts.
pub fn current<'a>(hours: &'a [Hour], now: &str) -> Option<&'a Hour> {
    hours
        .iter()
        .rev()
        .find(|h| h.ts.as_str() <= now && aqi_of(h).is_some())
}

/// AQI change versus the same hour a day earlier.
pub fn change_24h(hours: &[Hour], cur: &Hour) -> Option<f64> {
    let before = shift(&cur.ts, -24);
    let prev = hours.iter().find(|h| h.ts == before).and_then(aqi_of)?;
    Some((aqi_of(cur)? - prev).round())
}

pub fn avg_pm25(hours: &[Hour], from: &str, to: &str) -> Option<f64> {
    aqi::mean(
        hours
            .iter()
            .filter(|h| h.ts.as_str() >= from && h.ts.as_str() <= to)
            .filter_map(|h| h.pm2_5),
    )
    .map(aqi::round1)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub from: String,
    pub to: String,
    pub avg_aqi: f64,
    pub avg_pm25: Option<f64>,
    pub category: Category,
}

/// Cleanest `len`-hour window in the next 24 hours, only during daytime (07:00–22:00 local).
pub fn best_window(hours: &[Hour], now: &str, tz_offset: i64, len: usize) -> Option<Window> {
    let end = shift(now, 24);
    let upcoming: Vec<&Hour> = hours
        .iter()
        .filter(|h| h.ts.as_str() >= now && h.ts.as_str() <= end.as_str())
        .filter(|h| aqi_of(h).is_some())
        .collect();
    let daytime = |h: &Hour| local_hour(&h.ts, tz_offset).is_some_and(|hr| (7..22).contains(&hr));

    upcoming
        .windows(len)
        .filter(|w| w.iter().all(|h| daytime(h)))
        // consecutive hours only
        .filter(|w| shift(&w[0].ts, len as i64 - 1) == w[len - 1].ts)
        .map(|w| {
            let avg = aqi::mean(w.iter().filter_map(|h| aqi_of(h))).unwrap_or(f64::MAX);
            (w, avg)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(w, avg)| Window {
            from: w[0].ts.clone(),
            to: shift(&w[len - 1].ts, 1),
            avg_aqi: avg.round(),
            avg_pm25: aqi::mean(w.iter().filter_map(|h| h.pm2_5)).map(aqi::round1),
            category: Level::from_aqi(avg).category(),
        })
}

/// Average PM2.5 by local hour of day — shows the evening heating peak in coal-heated cities.
pub fn hourly_profile(hours: &[Hour], tz_offset: i64) -> Vec<Option<f64>> {
    let mut sums = [(0.0f64, 0u32); 24];
    for h in hours {
        if let (Some(hr), Some(v)) = (local_hour(&h.ts, tz_offset), h.pm2_5) {
            sums[hr as usize].0 += v;
            sums[hr as usize].1 += 1;
        }
    }
    sums.iter()
        .map(|(s, n)| (*n > 0).then(|| aqi::round1(s / *n as f64)))
        .collect()
}

/// Number of local days whose mean PM2.5 is above the WHO daily guideline (needs ≥18 hours of data).
pub fn who_days_exceeded(hours: &[Hour], tz_offset: i64) -> (usize, usize) {
    use std::collections::BTreeMap;
    let mut days: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for h in hours {
        if let (Some(d), Some(v)) = (local_date(&h.ts, tz_offset), h.pm2_5) {
            days.entry(d).or_default().push(v);
        }
    }
    let full: Vec<f64> = days
        .values()
        .filter(|v| v.len() >= 18)
        .filter_map(|v| aqi::mean(v.iter().copied()))
        .collect();
    let exceeded = full.iter().filter(|m| **m > aqi::WHO_PM25_DAILY).count();
    (exceeded, full.len())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapDay {
    /// Local date "YYYY-MM-DD".
    pub date: String,
    /// AQI per local hour 0..23, `None` where there is no data.
    pub hours: Vec<Option<f64>>,
}

/// Day × hour AQI grid in local time, oldest day first. Partial days are kept.
pub fn heatmap(hours: &[Hour], tz_offset: i64) -> Vec<HeatmapDay> {
    use std::collections::BTreeMap;
    let mut days: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
    for h in hours {
        let (Some(date), Some(hour), Some(aqi)) = (
            local_date(&h.ts, tz_offset),
            local_hour(&h.ts, tz_offset),
            aqi_of(h),
        ) else {
            continue;
        };
        days.entry(date).or_insert_with(|| vec![None; 24])[hour as usize] = Some(aqi.round());
    }
    days.into_iter()
        .map(|(date, hours)| HeatmapDay { date, hours })
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LeadAccuracy {
    pub lead_hours: i64,
    pub samples: usize,
    /// Mean absolute error of PM2.5, µg/m³.
    pub mae_pm25: Option<f64>,
    /// Mean absolute error of US AQI.
    pub mae_aqi: Option<f64>,
    /// Average (forecast − actual) of AQI: positive means the forecast overestimates.
    pub bias_aqi: Option<f64>,
    /// Share of hours where the forecast hit the same AQI category, 0..1.
    pub category_hit: Option<f64>,
}

/// Accuracy per forecast lead time. Leads without samples are still listed (samples = 0).
pub fn forecast_accuracy(pairs: &[crate::db::ForecastPair], leads: &[i64]) -> Vec<LeadAccuracy> {
    leads
        .iter()
        .map(|&lead| {
            let mut pm_err = Vec::new();
            let mut aqi_err = Vec::new();
            let mut bias = Vec::new();
            let mut hits = Vec::new();
            for p in pairs.iter().filter(|p| p.lead_hours == lead) {
                if let (Some(f), Some(a)) = (p.forecast_pm25, p.actual_pm25) {
                    pm_err.push((f - a).abs());
                }
                let f_aqi = p.forecast_aqi.or(p.forecast_pm25.map(aqi::aqi_from_pm25));
                let a_aqi = p.actual_aqi.or(p.actual_pm25.map(aqi::aqi_from_pm25));
                if let (Some(f), Some(a)) = (f_aqi, a_aqi) {
                    aqi_err.push((f - a).abs());
                    bias.push(f - a);
                    hits.push(if Level::from_aqi(f) == Level::from_aqi(a) {
                        1.0
                    } else {
                        0.0
                    });
                }
            }
            LeadAccuracy {
                lead_hours: lead,
                samples: aqi_err.len().max(pm_err.len()),
                mae_pm25: aqi::mean(pm_err).map(aqi::round1),
                mae_aqi: aqi::mean(aqi_err).map(aqi::round1),
                bias_aqi: aqi::mean(bias).map(aqi::round1),
                category_hit: aqi::mean(hits).map(|v| (v * 100.0).round() / 100.0),
            }
        })
        .collect()
}

pub fn worst<'a>(hours: &'a [Hour], from: &str, to: &str) -> Option<&'a Hour> {
    hours
        .iter()
        .filter(|h| h.ts.as_str() >= from && h.ts.as_str() <= to)
        .filter(|h| aqi_of(h).is_some())
        .max_by(|a, b| {
            aqi_of(a)
                .unwrap_or(0.0)
                .total_cmp(&aqi_of(b).unwrap_or(0.0))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(ts: &str, pm: f64) -> Hour {
        Hour {
            ts: ts.into(),
            pm2_5: Some(pm),
            ..Default::default()
        }
    }

    fn day(date: &str, values: impl Fn(u32) -> f64) -> Vec<Hour> {
        (0..24)
            .map(|h| hour(&format!("{date}T{h:02}:00"), values(h)))
            .collect()
    }

    #[test]
    fn heatmap_groups_by_local_day_and_hour() {
        let hours = day("2026-12-18", |h| h as f64);
        let grid = heatmap(&hours, 5);
        // 00:00–18:00 UTC is 05:00–23:00 local on the 18th, 19:00–23:00 UTC spills into the 19th.
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[0].date, "2026-12-18");
        assert!(grid[0].hours[0].is_none() && grid[0].hours[5].is_some());
        assert_eq!(grid[1].date, "2026-12-19");
        assert!(grid[1].hours[4].is_some() && grid[1].hours[5].is_none());
    }

    #[test]
    fn forecast_accuracy_per_lead() {
        use crate::db::ForecastPair;
        let pair = |lead, f: f64, a: f64| ForecastPair {
            lead_hours: lead,
            forecast_pm25: Some(f / 2.0),
            forecast_aqi: Some(f),
            actual_pm25: Some(a / 2.0),
            actual_aqi: Some(a),
            ..Default::default()
        };
        let pairs = vec![
            pair(6, 100.0, 90.0),
            pair(6, 80.0, 90.0),
            pair(24, 160.0, 100.0),
        ];
        let acc = forecast_accuracy(&pairs, &[6, 24, 48]);
        assert_eq!(acc[0].samples, 2);
        assert_eq!(acc[0].mae_aqi, Some(10.0));
        assert_eq!(acc[0].mae_pm25, Some(5.0));
        assert_eq!(acc[0].bias_aqi, Some(0.0));
        assert_eq!(acc[0].category_hit, Some(1.0), "all 'moderate'");
        assert_eq!(acc[1].bias_aqi, Some(60.0), "overestimated");
        assert_eq!(acc[1].category_hit, Some(0.0), "unhealthy vs moderate");
        assert_eq!(acc[2].samples, 0);
        assert_eq!(acc[2].mae_aqi, None);
    }

    #[test]
    fn shift_crosses_days() {
        assert_eq!(shift("2026-12-31T23:00", 2), "2027-01-01T01:00");
        assert_eq!(shift("2026-12-18T00:00", -24), "2026-12-17T00:00");
    }

    #[test]
    fn current_ignores_future_and_empty_hours() {
        let mut hours = day("2026-12-18", |h| h as f64);
        hours[10].pm2_5 = None;
        let cur = current(&hours, "2026-12-18T10:00").unwrap();
        assert_eq!(cur.ts, "2026-12-18T09:00");
    }

    #[test]
    fn best_window_is_daytime_and_cleanest() {
        // UTC+5: local 07:00 = 02:00 UTC. Make 09:00–10:00 UTC (14–15 local) the cleanest daytime hours,
        // and 22:00 UTC (03:00 local, night) even cleaner — it must be ignored.
        let mut hours = day("2026-12-18", |h| match h {
            9 | 10 => 5.0,
            22 => 1.0,
            _ => 60.0,
        });
        hours.extend(day("2026-12-19", |_| 60.0));
        let w = best_window(&hours, "2026-12-18T00:00", 5, 2).unwrap();
        assert_eq!(w.from, "2026-12-18T09:00");
        assert_eq!(w.to, "2026-12-18T11:00");
        assert!(w.avg_aqi < 51.0);
    }

    #[test]
    fn profile_uses_local_hours() {
        let hours = day("2026-12-18", |h| if h == 14 { 100.0 } else { 10.0 });
        let p = hourly_profile(&hours, 5);
        assert_eq!(p[19], Some(100.0)); // 14 UTC = 19 local
        assert_eq!(p[0], Some(10.0));
    }

    #[test]
    fn who_days_counts_only_full_days() {
        let mut hours = day("2026-12-16", |_| 30.0);
        hours.extend(day("2026-12-17", |_| 5.0));
        hours.push(hour("2026-12-18T05:00", 99.0));
        let (exceeded, total) = who_days_exceeded(&hours, 0);
        assert_eq!((exceeded, total), (1, 2));
    }
}
