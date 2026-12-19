//! Client for the free Open-Meteo APIs (no API key needed).
//! Air quality comes from CAMS model data, weather from the regular forecast API.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Context;
use reqwest::{Client, StatusCode};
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
    /// First retry delay; doubles on each attempt (1s → 2s → 4s by default).
    retry_base: Duration,
}

const ATTEMPTS: u32 = 4;

/// Errors worth retrying: network problems, rate limiting and server-side failures.
fn is_transient(status: Option<StatusCode>) -> bool {
    match status {
        None => true,
        Some(s) => s == StatusCode::TOO_MANY_REQUESTS || s.is_server_error(),
    }
}

impl OpenMeteo {
    pub fn new(air_url: String, weather_url: String) -> anyhow::Result<Self> {
        Self::with_retry_base(air_url, weather_url, Duration::from_secs(1))
    }

    pub fn with_retry_base(
        air_url: String,
        weather_url: String,
        retry_base: Duration,
    ) -> anyhow::Result<Self> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(40))
            .user_agent(concat!("taza-aua/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            client,
            air_url,
            weather_url,
            retry_base,
        })
    }

    async fn get_text(&self, url: &str, query: &[(&str, String)]) -> anyhow::Result<String> {
        let mut delay = self.retry_base;
        let mut attempt = 1;
        loop {
            let result = async {
                let response = self.client.get(url).query(query).send().await?;
                let response = response.error_for_status()?;
                response.text().await
            }
            .await;
            match result {
                Ok(text) => return Ok(text),
                Err(e) if attempt < ATTEMPTS && is_transient(e.status()) => {
                    tracing::debug!(
                        attempt,
                        "transient error from {url}: {e}; retrying in {delay:?}"
                    );
                    tokio::time::sleep(delay).await;
                    delay *= 2;
                    attempt += 1;
                }
                Err(e) => return Err(e).with_context(|| format!("after {attempt} attempt(s)")),
            }
        }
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

    async fn flaky_server(
        fail_times: usize,
        fail_status: u16,
    ) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let app = axum::Router::new().fallback(move || {
            let counter = counter.clone();
            async move {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                if n < fail_times {
                    (
                        axum::http::StatusCode::from_u16(fail_status).unwrap(),
                        String::new(),
                    )
                } else {
                    (axum::http::StatusCode::OK, AIR.to_owned())
                }
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/air", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, hits)
    }

    #[tokio::test]
    async fn retries_transient_errors() {
        let (url, hits) = flaky_server(2, 503).await;
        let api = OpenMeteo::with_retry_base(url.clone(), url, Duration::from_millis(5)).unwrap();
        let rows = api.fetch(49.8, 73.1, 1, 1).await.unwrap();
        assert_eq!(rows.len(), 3);
        // air: 2 failures + 1 success; weather hits the same server afterwards
        assert!(hits.load(std::sync::atomic::Ordering::SeqCst) >= 3);
    }

    #[tokio::test]
    async fn does_not_retry_client_errors() {
        let (url, hits) = flaky_server(10, 400).await;
        let api = OpenMeteo::with_retry_base(
            url.clone(),
            "http://127.0.0.1:9/none".into(),
            Duration::from_millis(5),
        )
        .unwrap();
        let err = api.fetch(49.8, 73.1, 1, 1).await.unwrap_err();
        assert!(format!("{err:#}").contains("400"), "{err:#}");
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn gives_up_after_max_attempts() {
        let (url, hits) = flaky_server(100, 502).await;
        let api = OpenMeteo::with_retry_base(url.clone(), url, Duration::from_millis(1)).unwrap();
        assert!(api.fetch(49.8, 73.1, 1, 1).await.is_err());
        // air request gives up after ATTEMPTS; weather runs in parallel and also retries
        assert!(hits.load(std::sync::atomic::Ordering::SeqCst) >= ATTEMPTS as usize);
    }

    #[test]
    fn works_without_weather() {
        let rows = parse(AIR, None).unwrap();
        assert!(rows.iter().all(|r| r.temperature.is_none()));
    }
}
