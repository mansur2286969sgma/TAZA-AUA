//! US AQI scale, PM2.5 → AQI conversion and a few pure helpers used by the API.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Good,
    Moderate,
    Sensitive,
    Unhealthy,
    VeryUnhealthy,
    Hazardous,
}

#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub key: Level,
    pub label: &'static str,
    pub color: &'static str,
}

impl Level {
    pub fn from_aqi(aqi: f64) -> Self {
        match aqi.round() as i64 {
            i64::MIN..=50 => Level::Good,
            51..=100 => Level::Moderate,
            101..=150 => Level::Sensitive,
            151..=200 => Level::Unhealthy,
            201..=300 => Level::VeryUnhealthy,
            _ => Level::Hazardous,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::Good => "Хорошо",
            Level::Moderate => "Умеренно",
            Level::Sensitive => "Вредно для чувствительных",
            Level::Unhealthy => "Вредно",
            Level::VeryUnhealthy => "Очень вредно",
            Level::Hazardous => "Опасно",
        }
    }

    pub fn label_in(self, lang: crate::lang::Lang) -> &'static str {
        match lang {
            crate::lang::Lang::Ru => self.label(),
            crate::lang::Lang::Kk => match self {
                Level::Good => "Жақсы",
                Level::Moderate => "Орташа",
                Level::Sensitive => "Сезімтал топтарға зиянды",
                Level::Unhealthy => "Зиянды",
                Level::VeryUnhealthy => "Өте зиянды",
                Level::Hazardous => "Қауіпті",
            },
            crate::lang::Lang::En => match self {
                Level::Good => "Good",
                Level::Moderate => "Moderate",
                Level::Sensitive => "Unhealthy for sensitive groups",
                Level::Unhealthy => "Unhealthy",
                Level::VeryUnhealthy => "Very unhealthy",
                Level::Hazardous => "Hazardous",
            },
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Level::Good => "#22c55e",
            Level::Moderate => "#eab308",
            Level::Sensitive => "#f97316",
            Level::Unhealthy => "#ef4444",
            Level::VeryUnhealthy => "#a855f7",
            Level::Hazardous => "#7f1d1d",
        }
    }

    pub fn category(self) -> Category {
        Category {
            key: self,
            label: self.label(),
            color: self.color(),
        }
    }
}

/// EPA breakpoints (2024 revision) for PM2.5, µg/m³.
const PM25_BREAKPOINTS: [(f64, f64, f64, f64); 6] = [
    (0.0, 9.0, 0.0, 50.0),
    (9.1, 35.4, 51.0, 100.0),
    (35.5, 55.4, 101.0, 150.0),
    (55.5, 125.4, 151.0, 200.0),
    (125.5, 225.4, 201.0, 300.0),
    (225.5, 325.4, 301.0, 500.0),
];

/// Used only when the source does not provide `us_aqi` for an hour.
pub fn aqi_from_pm25(pm25: f64) -> f64 {
    let c = (pm25.max(0.0) * 10.0).trunc() / 10.0;
    for (c_lo, c_hi, i_lo, i_hi) in PM25_BREAKPOINTS {
        if c <= c_hi {
            let c_lo = c_lo.min(c);
            return ((i_hi - i_lo) / (c_hi - c_lo) * (c - c_lo) + i_lo).round();
        }
    }
    500.0
}

/// WHO 2021 guideline: 24-hour mean PM2.5 should not exceed 15 µg/m³.
pub const WHO_PM25_DAILY: f64 = 15.0;

pub fn mean(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values
        .into_iter()
        .fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    (n > 0).then(|| sum / n as f64)
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_us_aqi_scale() {
        assert_eq!(Level::from_aqi(0.0), Level::Good);
        assert_eq!(Level::from_aqi(50.4), Level::Good);
        assert_eq!(Level::from_aqi(51.0), Level::Moderate);
        assert_eq!(Level::from_aqi(150.0), Level::Sensitive);
        assert_eq!(Level::from_aqi(199.0), Level::Unhealthy);
        assert_eq!(Level::from_aqi(250.0), Level::VeryUnhealthy);
        assert_eq!(Level::from_aqi(420.0), Level::Hazardous);
    }

    #[test]
    fn pm25_conversion_matches_epa_table() {
        assert_eq!(aqi_from_pm25(0.0), 0.0);
        assert_eq!(aqi_from_pm25(9.0), 50.0);
        assert_eq!(aqi_from_pm25(35.4), 100.0);
        assert_eq!(aqi_from_pm25(55.5), 151.0);
        assert_eq!(aqi_from_pm25(1000.0), 500.0);
        let mid = aqi_from_pm25(22.0);
        assert!((70.0..=75.0).contains(&mid), "got {mid}");
    }

    #[test]
    fn mean_handles_empty() {
        assert_eq!(mean(Vec::<f64>::new()), None);
        assert_eq!(mean([1.0, 2.0, 3.0]), Some(2.0));
    }
}
