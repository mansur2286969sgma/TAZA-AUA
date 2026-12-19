//! End-to-end tests of the HTTP API on an in-memory database (no network needed).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use taza_aua_backend::ai::Advisor;
use taza_aua_backend::analysis::{now_hour, shift};
use taza_aua_backend::api::{AppState, router};
use taza_aua_backend::db;
use taza_aua_backend::openmeteo::HourRow;
use tower::ServiceExt;

async fn app() -> axum::Router {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    let rows: Vec<HourRow> = (-48..48)
        .map(|i| HourRow {
            ts: shift(&now, i),
            pm2_5: Some(20.0 + (i.rem_euclid(24)) as f64),
            us_aqi: Some(60.0 + (i.rem_euclid(24)) as f64),
            ..Default::default()
        })
        .collect();
    db::upsert_hours(&pool, 4, &rows).await.unwrap(); // Karaganda
    router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    })
}

async fn raw(app: axum::Router, uri: &str) -> (StatusCode, String, String) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let disposition = response
        .headers()
        .get("content-disposition")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        disposition,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

async fn call(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map(|b| Body::from(b.to_owned())).unwrap_or_default())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn lists_all_cities_with_current_data_for_seeded_one() {
    let (status, body) = call(app().await, "GET", "/api/cities", None).await;
    assert_eq!(status, StatusCode::OK);
    let cities = body.as_array().unwrap();
    assert_eq!(cities.len(), 18);
    let kar = cities.iter().find(|c| c["slug"] == "karaganda").unwrap();
    assert!(kar["current"]["aqi"].as_f64().unwrap() >= 60.0);
    assert!(kar["pm25Avg24h"].is_number());
    let ast = cities.iter().find(|c| c["slug"] == "astana").unwrap();
    assert!(ast["current"].is_null());
}

#[tokio::test]
async fn city_detail_has_series_forecast_and_window() {
    let (status, body) = call(app().await, "GET", "/api/cities/karaganda", None).await;
    assert_eq!(status, StatusCode::OK);
    let series = body["series"].as_array().unwrap();
    assert!(series.iter().any(|p| p["forecast"] == true));
    assert!(series.iter().any(|p| p["forecast"] == false));
    assert_eq!(body["hourlyProfile"].as_array().unwrap().len(), 24);
    let heatmap = body["heatmap"].as_array().unwrap();
    assert!(heatmap.len() >= 2);
    assert_eq!(heatmap[0]["hours"].as_array().unwrap().len(), 24);
    assert!(body["bestWindow"]["from"].is_string());
}

#[tokio::test]
async fn unknown_city_is_404() {
    let (status, body) = call(app().await, "GET", "/api/cities/atlantis", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].as_str().unwrap().contains("atlantis"));
}

#[tokio::test]
async fn ranking_validates_period() {
    let (status, body) = call(app().await, "GET", "/api/ranking?period=24h", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["items"][0]["slug"], "karaganda");
    let (status, _) = call(app().await, "GET", "/api/ranking?period=1y", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn advice_falls_back_to_rules_without_ai() {
    let (status, body) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(r#"{"profile":"child","question":"Можно гулять?"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["source"], "rules");
    assert!(body["text"].as_str().unwrap().contains("Караганда"));

    let long = "а".repeat(301);
    let (status, _) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(&format!(r#"{{"question":"{long}"}}"#)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn exports_past_hours_as_csv() {
    let (status, disposition, body) =
        raw(app().await, "/api/cities/karaganda/export.csv?days=1").await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.contains("taza-aua-karaganda-1d.csv"));
    let mut lines = body.lines();
    assert!(lines.next().unwrap().starts_with("ts_utc,local_time,pm2_5"));
    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), 25, "24 hours back + current hour, no forecast");
    assert_eq!(rows[0].split(',').count(), 11);

    let (status, _, _) = raw(app().await, "/api/cities/karaganda/export.csv?days=500").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn digest_without_ai_uses_rules() {
    let (status, body) = call(app().await, "GET", "/api/digest", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["source"], "rules");
    let text = body["text"].as_str().unwrap();
    assert!(text.contains("Караганда"), "{text}");
    assert!(text.contains("из 1 городов"), "{text}");
}

#[test]
fn digest_rules_mentions_worst_best_and_jump() {
    let rows = vec![
        ("Темиртау".to_owned(), 180.0, Some(45.0)),
        ("Атырау".to_owned(), 40.0, Some(-5.0)),
        ("Астана".to_owned(), 120.0, None),
    ];
    let text = taza_aua_backend::api::digest_rules(&rows, taza_aua_backend::lang::Lang::Ru);
    assert!(text.contains("Темиртау: AQI 180"));
    assert!(text.contains("Атырау: AQI 40"));
    assert!(text.contains("в 2 из 3 городов"));
    assert!(text.contains("+45 AQI"));
}

#[tokio::test]
async fn english_digest_and_advice() {
    let (_, body) = call(app().await, "GET", "/api/digest?lang=en", None).await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("The worst air is in Karaganda"),
        "{body}"
    );
    let (_, body) = call(
        app().await,
        "POST",
        "/api/cities/karaganda/advice",
        Some(r#"{"profile":"elderly","lang":"en"}"#),
    )
    .await;
    assert!(
        body["text"]
            .as_str()
            .unwrap()
            .contains("Right now in Karaganda"),
        "{body}"
    );
    let (_, body) = call(app().await, "GET", "/api/ranking?period=24h", None).await;
    assert_eq!(body["items"][0]["regionEn"], "Karaganda Region");
}

#[tokio::test]
async fn status_reports_fresh_data() {
    let (status, body) = call(app().await, "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["freshness"]["stale"], false, "{body}");
    assert!(body["freshness"]["ageMinutes"].as_i64().unwrap() < 60);
    assert_eq!(body["ai"]["enabled"], false);
}

#[tokio::test]
async fn status_is_stale_without_data() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let app = router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    });
    let (_, body) = call(app, "GET", "/api/status", None).await;
    assert_eq!(body["freshness"]["stale"], true);
    assert!(body["freshness"]["latestObservation"].is_null());
}

#[tokio::test]
async fn collector_order_starts_with_cities_without_data() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    let now = now_hour();
    let row = |ts: String| HourRow {
        ts,
        pm2_5: Some(10.0),
        ..Default::default()
    };
    // Astana (id 1) fresh, Almaty (id 2) old, everything else empty.
    db::upsert_hours(&pool, 1, &[row(now.clone())])
        .await
        .unwrap();
    db::upsert_hours(&pool, 2, &[row(shift(&now, -48))])
        .await
        .unwrap();
    let order: Vec<String> = db::cities_by_staleness(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.slug)
        .collect();
    assert_eq!(order.len(), 18);
    assert!(
        !order[..16].contains(&"astana".to_owned()) && !order[..16].contains(&"almaty".to_owned())
    );
    assert_eq!(&order[16..], ["almaty", "astana"]);
}
