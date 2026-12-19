//! Weekly report: the last 7 full days vs the 7 before, for one city.

use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::analysis::{self as an, WeekStats};
use crate::aqi::Level;
use crate::db::{self, City};
use crate::lang::Lang;

/// A change smaller than this (in %) is reported as "about the same".
const SAME_PCT: i64 = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weekly {
    pub this_week: WeekStats,
    pub previous_week: WeekStats,
    /// PM2.5 change vs the previous week, %; negative = cleaner.
    pub pm25_change_pct: Option<i64>,
}

pub fn change_pct(this: &WeekStats, prev: &WeekStats) -> Option<i64> {
    match (this.avg_pm25, prev.avg_pm25) {
        (Some(a), Some(b)) if b > 0.0 => Some(((a / b - 1.0) * 100.0).round() as i64),
        _ => None,
    }
}

/// Loads the data and computes the report for "today" in local time.
pub async fn compute(pool: &SqlitePool, city: &City, tz_offset: i64) -> sqlx::Result<Weekly> {
    let now = an::now_hour();
    let hours = db::hours(pool, Some(city.id), &an::shift(&now, -16 * 24), &now).await?;
    let (this_week, previous_week) = an::week_pair(&hours, tz_offset, an::local_today(tz_offset));
    Ok(Weekly {
        pm25_change_pct: change_pct(&this_week, &previous_week),
        this_week,
        previous_week,
    })
}

/// "2026-12-13" → "13.12"
fn short(date: &str) -> String {
    match (date.get(8..10), date.get(5..7)) {
        (Some(d), Some(m)) => format!("{d}.{m}"),
        _ => date.to_owned(),
    }
}

/// Plain-language report without AI (also used by the Telegram bot).
pub fn rules_text(w: &Weekly, lang: Lang) -> String {
    let t = &w.this_week;
    let (Some(aqi), Some(pm)) = (t.avg_aqi, t.avg_pm25) else {
        return format!(
            "• {}",
            lang.pick3(
                "За прошедшую неделю пока мало данных.",
                "Not enough data for the past week yet.",
                "Өткен апта бойынша әзірге деректер аз.",
            )
        );
    };
    let label = Level::from_aqi(aqi).label_in(lang);
    let period = format!("{}–{}", short(&t.from), short(&t.to));
    let mut lines = vec![match lang {
        Lang::Ru => {
            format!("Неделя {period}: средний AQI {aqi:.0} — «{label}», PM2.5 {pm:.0} мкг/м³.")
        }
        Lang::En => {
            format!("Week {period}: average AQI {aqi:.0} — “{label}”, PM2.5 {pm:.0} µg/m³.")
        }
        Lang::Kk => {
            format!("Апта {period}: орташа AQI {aqi:.0} — «{label}», PM2.5 {pm:.0} мкг/м³.")
        }
    }];
    if let Some(pct) = w.pm25_change_pct {
        let abs = pct.abs();
        lines.push(match (lang, pct) {
            (Lang::Ru, p) if p.abs() < SAME_PCT => {
                "По сравнению с прошлой неделей воздух примерно такой же.".into()
            }
            (Lang::Ru, p) if p < 0 => {
                format!("По сравнению с прошлой неделей воздух стал чище на {abs}%.")
            }
            (Lang::Ru, _) => {
                format!("По сравнению с прошлой неделей воздух стал грязнее на {abs}%.")
            }
            (Lang::En, p) if p.abs() < SAME_PCT => {
                "The air was about the same as the week before.".into()
            }
            (Lang::En, p) if p < 0 => format!("The air was {abs}% cleaner than the week before."),
            (Lang::En, _) => format!("The air was {abs}% dirtier than the week before."),
            (Lang::Kk, p) if p.abs() < SAME_PCT => {
                "Өткен аптамен салыстырғанда ауа шамамен өзгерген жоқ.".into()
            }
            (Lang::Kk, p) if p < 0 => format!("Өткен аптамен салыстырғанда ауа {abs}% тазарды."),
            (Lang::Kk, _) => format!("Өткен аптамен салыстырғанда ауа {abs}% ластанды."),
        });
    }
    if let (Some(worst), Some(best)) = (&t.worst_day, &t.best_day) {
        let (wd, bd) = (short(&worst.date), short(&best.date));
        let (wa, ba) = (worst.avg_aqi, best.avg_aqi);
        lines.push(match lang {
            Lang::Ru => format!(
                "Самый грязный день — {wd} (AQI {wa:.0}), самый чистый — {bd} (AQI {ba:.0})."
            ),
            Lang::En => {
                format!("Dirtiest day — {wd} (AQI {wa:.0}), cleanest — {bd} (AQI {ba:.0}).")
            }
            Lang::Kk => {
                format!("Ең лас күн — {wd} (AQI {wa:.0}), ең таза күн — {bd} (AQI {ba:.0}).")
            }
        });
    }
    let (days, total, smog) = (t.days_above_who, t.days_with_data, t.smog_hours);
    lines.push(match lang {
        Lang::Ru => {
            format!("Дней выше нормы ВОЗ: {days} из {total}; часов со смогом (AQI 150+): {smog}.")
        }
        Lang::En => {
            format!("Days above the WHO limit: {days} of {total}; smog hours (AQI 150+): {smog}.")
        }
        Lang::Kk => format!(
            "ДДСҰ нормасынан асқан күндер: {days} / {total}; түтінді сағаттар (AQI 150+): {smog}."
        ),
    });
    lines
        .into_iter()
        .map(|l| format!("• {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Data handed to the AI (same numbers the rules use).
pub fn ai_data(city_name: &str, w: &Weekly) -> Value {
    json!({ "city": city_name, "weekly": w })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::DayStat;

    fn week(from: &str, to: &str, aqi: f64, pm: f64) -> WeekStats {
        WeekStats {
            from: from.into(),
            to: to.into(),
            days_with_data: 7,
            avg_aqi: Some(aqi),
            avg_pm25: Some(pm),
            days_above_who: 5,
            smog_hours: 30,
            worst_day: Some(DayStat {
                date: "2026-12-12".into(),
                avg_aqi: 210.0,
                avg_pm25: Some(130.0),
            }),
            best_day: Some(DayStat {
                date: "2026-12-09".into(),
                avg_aqi: 70.0,
                avg_pm25: Some(20.0),
            }),
        }
    }

    fn report(this_pm: f64, prev_pm: f64) -> Weekly {
        let this_week = week("2026-12-08", "2026-12-14", 160.0, this_pm);
        let previous_week = week("2026-12-01", "2026-12-07", 100.0, prev_pm);
        Weekly {
            pm25_change_pct: change_pct(&this_week, &previous_week),
            this_week,
            previous_week,
        }
    }

    #[test]
    fn russian_report_mentions_all_facts() {
        let text = rules_text(&report(75.0, 50.0), Lang::Ru);
        assert!(
            text.contains("Неделя 08.12–14.12: средний AQI 160 — «Вредно»"),
            "{text}"
        );
        assert!(text.contains("стал грязнее на 50%"), "{text}");
        assert!(
            text.contains("Самый грязный день — 12.12 (AQI 210)"),
            "{text}"
        );
        assert!(
            text.contains("Дней выше нормы ВОЗ: 5 из 7; часов со смогом (AQI 150+): 30"),
            "{text}"
        );
    }

    #[test]
    fn english_and_kazakh_reports() {
        assert!(rules_text(&report(40.0, 50.0), Lang::En).contains("20% cleaner"));
        assert!(rules_text(&report(51.0, 50.0), Lang::En).contains("about the same"));
        let kk = rules_text(&report(40.0, 50.0), Lang::Kk);
        assert!(
            kk.contains("ауа 20% тазарды") && kk.contains("Ең лас күн — 12.12"),
            "{kk}"
        );
    }

    #[test]
    fn no_data_message() {
        let mut w = report(1.0, 1.0);
        w.this_week.avg_aqi = None;
        assert!(rules_text(&w, Lang::Ru).contains("мало данных"));
    }
}
