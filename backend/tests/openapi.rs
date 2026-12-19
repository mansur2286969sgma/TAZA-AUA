//! The published API description must match what the server actually does.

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
    let rows: Vec<HourRow> = (-30..30)
        .map(|i| HourRow {
            ts: shift(&now, i),
            pm2_5: Some(30.0),
            us_aqi: Some(90.0),
            ..Default::default()
        })
        .collect();
    db::upsert_hours(&pool, 4, &rows).await.unwrap();
    router(AppState {
        pool,
        advisor: Arc::new(Advisor::new(None, 5).unwrap()),
        tz_offset: 5,
        bot_username: None,
    })
}

async fn request(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<&Value>,
) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map(|b| Body::from(b.to_string())).unwrap_or_default())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    (
        status,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}

#[tokio::test]
async fn every_documented_operation_works() {
    let app = app().await;
    let (status, bytes) = request(app.clone(), "GET", "/api/openapi.json", None).await;
    assert_eq!(status, StatusCode::OK);
    let spec: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(spec["info"]["version"], env!("CARGO_PKG_VERSION"));

    let paths = spec["paths"].as_object().unwrap();
    assert_eq!(paths.len(), 10, "update this test when adding endpoints");
    for (path, ops) in paths {
        let uri = format!("/api{}", path.replace("{slug}", "karaganda"));
        for (method, op) in ops.as_object().unwrap() {
            let example = op["requestBody"]["content"]["application/json"]["example"].clone();
            let body = (!example.is_null()).then_some(&example);
            let (status, _) = request(app.clone(), &method.to_uppercase(), &uri, body).await;
            assert_eq!(status, StatusCode::OK, "{} {uri}", method.to_uppercase());
            assert!(
                op["responses"]["200"].is_object(),
                "{method} {path} documents its 200 response"
            );
        }
    }
}

#[tokio::test]
async fn documented_city_slugs_exist() {
    let app = app().await;
    let (_, bytes) = request(app.clone(), "GET", "/api/openapi.json", None).await;
    let spec: Value = serde_json::from_slice(&bytes).unwrap();
    let slugs = spec["components"]["parameters"]["Slug"]["schema"]["enum"]
        .as_array()
        .unwrap();
    assert_eq!(slugs.len(), 18);
    for slug in slugs {
        let (status, _) = request(
            app.clone(),
            "GET",
            &format!("/api/cities/{}", slug.as_str().unwrap()),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{slug}");
    }
}

#[tokio::test]
async fn docs_page_points_to_the_spec() {
    let (status, bytes) = request(app().await, "GET", "/api/docs", None).await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(bytes).unwrap();
    assert!(html.contains("SwaggerUIBundle") && html.contains("url: \"openapi.json\""));
}
