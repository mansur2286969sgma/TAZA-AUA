//! Client for the free Open-Meteo APIs (no API key needed).
//! Air quality comes from CAMS model data, weather from the regular forecast API.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Context;
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HourRow {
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

#[derive(Deserialize)]
struct AirResponse {
    hourly: AirHourly,
}

#[derive(Deserialize)]
struct AirHourly {
    time: Vec<String>,
    #[serde(default)]
    pm2_5: Vec<Option<f64>>,
    #[serde(default)]
    pm10: Vec<Option<f64>>,
    #[serde(default)]
    nitrogen_dioxide: Vec<Option<f64>>,
    #[serde(default)]
    sulphur_dioxide: Vec<Option<f64>>,
    #[serde(default)]
    carbon_monoxide: Vec<Option<f64>>,
    #[serde(default)]
    ozone: Vec<Option<f64>>,
    #[serde(default)]
    us_aqi: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct WeatherResponse {
    hourly: WeatherHourly,
}

#[derive(Deserialize)]
struct WeatherHourly {
    time: Vec<String>,
    #[serde(default)]
    temperature_2m: Vec<Option<f64>>,
    #[serde(default)]
    wind_speed_10m: Vec<Option<f64>>,
}

fn at(values: &[Option<f64>], i: usize) -> Option<f64> {
    values.get(i).copied().flatten().filter(|v| v.is_finite())
}

/// Merge the two hourly responses by timestamp. Air quality defines the set of hours.
pub fn parse(air_json: &str, weather_json: Option<&str>) -> anyhow::Result<Vec<HourRow>> {
    let air: AirResponse = serde_json::from_str(air_json).context("unexpected air-quality JSON")?;
    let mut rows: BTreeMap<String, HourRow> = BTreeMap::new();
    let h = &air.hourly;
    for (i, ts) in h.time.iter().enumerate() {
        rows.insert(
            ts.clone(),
            HourRow {
                ts: ts.clone(),
                pm2_5: at(&h.pm2_5, i),
                pm10: at(&h.pm10, i),
                no2: at(&h.nitrogen_dioxide, i),
                so2: at(&h.sulphur_dioxide, i),
                co: at(&h.carbon_monoxide, i),
                o3: at(&h.ozone, i),
                us_aqi: at(&h.us_aqi, i),
                ..Default::default()
            },
        );
    }
    if let Some(weather_json) = weather_json {
        let weather: WeatherResponse =
            serde_json::from_str(weather_json).context("unexpected weather JSON")?;
        let w = &weather.hourly;
        for (i, ts) in w.time.iter().enumerate() {
            if let Some(row) = rows.get_mut(ts) {
                row.temperature = at(&w.temperature_2m, i);
                row.wind_speed = at(&w.wind_speed_10m, i);
            }
        }
    }
    // Hours with no pollutant data at all are useless (happens at the far end of the forecast).
    Ok(rows
        .into_values()
        .filter(|r| r.pm2_5.is_some() || r.us_aqi.is_some())
        .collect())
}

pub struct OpenMeteo {
    client: Client,
    air_url: String,
    weather_url: String,
}

impl OpenMeteo {
    pub fn new(air_url: String, weather_url: String) -> anyhow::Result<Self> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(40))
            .user_agent("taza-aua/0.1 (+https://github.com)")
            .build()?;
        Ok(Self {
            client,
            air_url,
            weather_url,
        })
    }

    async fn get_text(&self, url: &str, query: &[(&str, String)]) -> anyhow::Result<String> {
        let response = self
            .client
            .get(url)
            .query(query)
            .send()
            .await?
            .error_for_status()?;
        Ok(response.text().await?)
    }

    pub async fn fetch(
        &self,
        lat: f64,
        lon: f64,
        past_days: u32,
        forecast_days: u32,
    ) -> anyhow::Result<Vec<HourRow>> {
        let base = [
            ("latitude", lat.to_string()),
            ("longitude", lon.to_string()),
            ("past_days", past_days.to_string()),
            ("forecast_days", forecast_days.to_string()),
            ("timezone", "GMT".to_owned()),
        ];
        let mut air_query = base.to_vec();
        air_query.push((
            "hourly",
            "pm10,pm2_5,carbon_monoxide,nitrogen_dioxide,sulphur_dioxide,ozone,us_aqi".to_owned(),
        ));
        let mut weather_query = base.to_vec();
        weather_query.push(("hourly", "temperature_2m,wind_speed_10m".to_owned()));

        let (air, weather) = tokio::join!(
            self.get_text(&self.air_url, &air_query),
            self.get_text(&self.weather_url, &weather_query)
        );
        let air = air.context("air-quality request failed")?;
        // Weather is a nice-to-have context for the AI; never lose air data because of it.
        let weather = match weather {
            Ok(text) => Some(text),
            Err(e) => {
                tracing::warn!("weather request failed: {e:#}");
                None
            }
        };
        parse(&air, weather.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: &str = include_str!("../tests/fixtures/air.json");
    const WEATHER: &str = include_str!("../tests/fixtures/weather.json");

    #[test]
    fn parses_and_merges_by_time() {
        let rows = parse(AIR, Some(WEATHER)).unwrap();
        assert_eq!(rows.len(), 3, "the hour without pollutants is dropped");
        assert_eq!(rows[0].ts, "2026-12-18T00:00");
        assert_eq!(rows[0].pm2_5, Some(41.2));
        assert_eq!(rows[0].us_aqi, Some(114.0));
        assert_eq!(rows[0].temperature, Some(-18.4));
        assert_eq!(rows[1].no2, None);
        assert_eq!(rows[2].wind_speed, None, "weather missing for this hour");
    }

    #[test]
    fn works_without_weather() {
        let rows = parse(AIR, None).unwrap();
        assert!(rows.iter().all(|r| r.temperature.is_none()));
    }
}
