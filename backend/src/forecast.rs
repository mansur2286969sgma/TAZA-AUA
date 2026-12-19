//! "Smart" forecast: a per-city, per-lead correction of the CAMS forecast learned from its own past errors.
//!
//! Model: for every city and forecast lead (6/24/48/72 h) a multiplicative factor
//! `median(actual / forecast)` over the last 30 days, shrunk towards 1 while there are few samples.
//! Factors for leads in between are interpolated linearly (lead 0 → factor 1).
//!
//! Evaluation is walk-forward: forecasts issued on day D are corrected with factors fitted only on
//! hours that had already happened before D — exactly what the live system could have known.
//! Fitting and testing on the same data would always look better than reality.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::analysis::{LeadAccuracy, forecast_accuracy};
use crate::db::ForecastPair;

/// Lookback window for fitting.
pub const FIT_DAYS: i64 = 30;
/// Shrinkage strength: with `n` samples the factor moves `n / (n + SHRINK)` of the way from 1.
const SHRINK: f64 = 24.0;
/// A lead needs at least this many samples to be corrected at all.
pub const MIN_SAMPLES: usize = 12;
const FACTOR_RANGE: (f64, f64) = (0.5, 2.0);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeadFactor {
    pub lead_hours: i64,
    pub pm25: f64,
    pub aqi: f64,
    pub samples: usize,
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    })
}

fn shrunk_ratio(ratios: Vec<f64>) -> f64 {
    let n = ratios.len() as f64;
    match median(ratios) {
        Some(m) => (1.0 + (m - 1.0) * n / (n + SHRINK)).clamp(FACTOR_RANGE.0, FACTOR_RANGE.1),
        None => 1.0,
    }
}

/// Fits correction factors for one city from settled forecast/actual pairs.
pub fn fit<'a>(
    pairs: impl IntoIterator<Item = &'a ForecastPair>,
    leads: &[i64],
) -> Vec<LeadFactor> {
    let mut by_lead: BTreeMap<i64, (Vec<f64>, Vec<f64>)> =
        leads.iter().map(|&l| (l, Default::default())).collect();
    for p in pairs {
        let Some((pm, aqi)) = by_lead.get_mut(&p.lead_hours) else {
            continue;
        };
        // Ratios of tiny values are noise.
        if let (Some(f), Some(a)) = (p.forecast_pm25, p.actual_pm25)
            && f >= 1.0
        {
            pm.push(a / f);
        }
        if let (Some(f), Some(a)) = (p.forecast_aqi, p.actual_aqi)
            && f >= 5.0
        {
            aqi.push(a / f);
        }
    }
    by_lead
        .into_iter()
        .map(|(lead_hours, (pm, aqi))| {
            let samples = pm.len().max(aqi.len());
            let enough = samples >= MIN_SAMPLES;
            LeadFactor {
                lead_hours,
                pm25: if enough { shrunk_ratio(pm) } else { 1.0 },
                aqi: if enough { shrunk_ratio(aqi) } else { 1.0 },
                samples,
            }
        })
        .collect()
}

/// Correction factor for an arbitrary lead, interpolated between the fitted leads.
pub fn factor_at(
    factors: &[LeadFactor],
    lead_hours: f64,
    pick: impl Fn(&LeadFactor) -> f64,
) -> f64 {
    let mut points: Vec<(f64, f64)> = vec![(0.0, 1.0)];
    points.extend(factors.iter().map(|f| (f.lead_hours as f64, pick(f))));
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if lead_hours <= 0.0 {
        return 1.0;
    }
    for w in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if lead_hours <= x1 {
            return y0 + (y1 - y0) * (lead_hours - x0) / (x1 - x0);
        }
    }
    points.last().map_or(1.0, |p| p.1)
}

pub fn is_active(factors: &[LeadFactor]) -> bool {
    factors.iter().any(|f| f.samples >= MIN_SAMPLES)
}

/// Relative change of the sample-weighted AQI error (negative = the correction is better),
/// over leads that have enough samples in both evaluations.
pub fn improvement(raw: &[LeadAccuracy], adjusted: &[LeadAccuracy]) -> Option<f64> {
    let (mut raw_sum, mut adj_sum, mut n) = (0.0, 0.0, 0usize);
    for (r, a) in raw.iter().zip(adjusted) {
        if let (Some(rm), Some(am)) = (r.mae_aqi, a.mae_aqi)
            && r.samples >= MIN_SAMPLES
        {
            raw_sum += rm * r.samples as f64;
            adj_sum += am * r.samples as f64;
            n += r.samples;
        }
    }
    (n > 0 && raw_sum > 0.0).then(|| adj_sum / raw_sum - 1.0)
}

/// The correction is shown to people only when the honest evaluation says it helps (≥3% less error).
pub fn helps(raw: &[LeadAccuracy], adjusted: &[LeadAccuracy]) -> bool {
    improvement(raw, adjusted).is_some_and(|d| d <= -0.03)
}

/// Applies the correction to a single forecast pair (used in evaluation).
fn corrected(pair: &ForecastPair, factors: &[LeadFactor]) -> ForecastPair {
    let lead = pair.lead_hours as f64;
    ForecastPair {
        forecast_pm25: pair
            .forecast_pm25
            .map(|v| v * factor_at(factors, lead, |f| f.pm25)),
        forecast_aqi: pair
            .forecast_aqi
            .map(|v| v * factor_at(factors, lead, |f| f.aqi)),
        ..pair.clone()
    }
}

/// Walk-forward evaluation: accuracy of the corrected forecast, fitted daily on the past only.
/// Pairs may come from several cities; each city gets its own factors.
pub fn walk_forward(pairs: &[ForecastPair], leads: &[i64]) -> Vec<LeadAccuracy> {
    forecast_accuracy(&walk_forward_corrected(pairs, leads), leads)
}

/// The same pairs with forecasts replaced by what the corrected model would have said at the time.
pub fn walk_forward_corrected(pairs: &[ForecastPair], leads: &[i64]) -> Vec<ForecastPair> {
    let mut by_city: BTreeMap<i64, Vec<&ForecastPair>> = BTreeMap::new();
    for p in pairs {
        by_city.entry(p.city_id).or_default().push(p);
    }
    let mut evaluated = Vec::with_capacity(pairs.len());
    for city_pairs in by_city.values() {
        // Group the forecasts by the day they were issued: the model is refitted once per day.
        let mut by_issue_day: BTreeMap<&str, Vec<&ForecastPair>> = BTreeMap::new();
        for p in city_pairs {
            by_issue_day.entry(&p.issued_at[..10]).or_default().push(p);
        }
        for (day, issued) in by_issue_day {
            let day_start = format!("{day}T00:00");
            let window_start = crate::analysis::shift(&day_start, -FIT_DAYS * 24);
            // Only hours that had already happened when the day began.
            let known = city_pairs
                .iter()
                .copied()
                .filter(|p| p.target_ts < day_start && p.target_ts >= window_start);
            let factors = fit(known, leads);
            evaluated.extend(issued.into_iter().map(|p| corrected(p, &factors)));
        }
    }
    evaluated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::shift;

    const LEADS: [i64; 4] = [6, 24, 48, 72];

    /// A forecast that is always `bias` times the truth (e.g. 0.8 = underestimates by 20%).
    fn biased_history(days: i64, bias: f64, lead: i64) -> Vec<ForecastPair> {
        let start = "2026-11-01T00:00";
        (0..days * 24)
            .map(|h| {
                let issued = shift(start, h);
                let target = shift(&issued, lead);
                let actual = 40.0 + 30.0 * ((h as f64) / 5.0).sin();
                ForecastPair {
                    city_id: 1,
                    issued_at: issued,
                    target_ts: target,
                    lead_hours: lead,
                    forecast_pm25: Some(actual * bias),
                    forecast_aqi: Some(actual * 2.0 * bias),
                    actual_pm25: Some(actual),
                    actual_aqi: Some(actual * 2.0),
                }
            })
            .collect()
    }

    #[test]
    fn learns_a_systematic_underestimate() {
        let pairs = biased_history(10, 0.8, 24);
        let factors = fit(&pairs, &LEADS);
        let f24 = factors.iter().find(|f| f.lead_hours == 24).unwrap();
        // True factor is 1.25; shrinkage pulls it slightly towards 1.
        assert!((1.2..1.25).contains(&f24.pm25), "{f24:?}");
        assert_eq!(factors[0].pm25, 1.0, "no data for 6 h → no correction");
    }

    #[test]
    fn few_samples_mean_no_correction() {
        let pairs = biased_history(1, 0.5, 6)[..5].to_vec();
        assert!(
            fit(&pairs, &LEADS)
                .iter()
                .all(|f| f.pm25 == 1.0 && f.aqi == 1.0)
        );
    }

    #[test]
    fn interpolates_between_leads() {
        let factors = vec![
            LeadFactor {
                lead_hours: 6,
                pm25: 1.2,
                aqi: 1.2,
                samples: 100,
            },
            LeadFactor {
                lead_hours: 24,
                pm25: 1.5,
                aqi: 1.5,
                samples: 100,
            },
        ];
        let pm = |h| factor_at(&factors, h, |f| f.pm25);
        assert_eq!(pm(0.0), 1.0);
        assert!((pm(3.0) - 1.1).abs() < 1e-9);
        assert!((pm(15.0) - 1.35).abs() < 1e-9);
        assert_eq!(pm(90.0), 1.5, "beyond the last lead the last factor holds");
    }

    #[test]
    fn walk_forward_beats_raw_forecast_on_biased_data_without_peeking() {
        let pairs = biased_history(20, 0.75, 24);
        let raw = forecast_accuracy(&pairs, &LEADS);
        let adjusted = walk_forward(&pairs, &LEADS);
        let raw24 = raw[1].mae_aqi.unwrap();
        let adj24 = adjusted[1].mae_aqi.unwrap();
        assert!(adj24 < raw24 * 0.5, "raw {raw24}, adjusted {adj24}");
        assert_eq!(
            raw[1].samples, adjusted[1].samples,
            "every pair is evaluated"
        );
    }

    #[test]
    fn walk_forward_does_not_help_unbiased_noise() {
        // Symmetric error: the correction should stay ≈1 and not make things worse.
        let mut pairs = biased_history(20, 1.0, 24);
        for (i, p) in pairs.iter_mut().enumerate() {
            let noise = if i % 2 == 0 { 1.2 } else { 1.0 / 1.2 };
            p.forecast_pm25 = p.forecast_pm25.map(|v| v * noise);
            p.forecast_aqi = p.forecast_aqi.map(|v| v * noise);
        }
        let raw = forecast_accuracy(&pairs, &LEADS)[1].mae_aqi.unwrap();
        let adjusted = walk_forward(&pairs, &LEADS)[1].mae_aqi.unwrap();
        assert!(adjusted <= raw * 1.05, "raw {raw}, adjusted {adjusted}");
    }

    #[test]
    fn helps_only_when_error_drops() {
        let acc = |mae: f64| LeadAccuracy {
            lead_hours: 24,
            samples: 100,
            mae_pm25: None,
            mae_aqi: Some(mae),
            bias_aqi: None,
            category_hit: None,
        };
        assert!(helps(&[acc(10.0)], &[acc(7.0)]));
        assert!(!helps(&[acc(10.0)], &[acc(9.9)]), "1% is noise");
        assert!(!helps(&[acc(10.0)], &[acc(12.0)]));
        assert!(!helps(&[], &[]));
        assert!((improvement(&[acc(10.0)], &[acc(7.0)]).unwrap() + 0.3).abs() < 1e-9);
    }

    #[test]
    fn first_day_has_no_history_so_it_is_not_corrected() {
        let pairs = biased_history(1, 0.5, 6);
        let raw = forecast_accuracy(&pairs, &LEADS);
        let adjusted = walk_forward(&pairs, &LEADS);
        assert_eq!(raw[0].mae_aqi, adjusted[0].mae_aqi);
    }
}
