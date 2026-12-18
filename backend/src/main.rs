use std::sync::Arc;

use taza_aua_backend::{ai::Advisor, api, collector, config::Config, db, openmeteo::OpenMeteo};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    let cfg = Config::from_env();
    let pool = db::connect(&cfg.database_url).await?;
    match &cfg.ai {
        Some(ai) => tracing::info!(model = %ai.model, url = %ai.base_url, "AI advisor enabled"),
        None => tracing::warn!("AI_BASE_URL/AI_MODEL not set — advisor works in rule-based mode"),
    }
    let advisor = Arc::new(Advisor::new(cfg.ai.clone(), cfg.ai_max_per_minute)?);

    let source = OpenMeteo::new(cfg.air_api_url.clone(), cfg.weather_api_url.clone())?;
    collector::spawn(pool.clone(), source, cfg.collect_interval_min);

    let app = api::router(api::AppState {
        pool,
        advisor,
        tz_offset: cfg.tz_offset_hours,
    })
    .layer(CorsLayer::permissive())
    .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&cfg.bind_address).await?;
    tracing::info!("Taza Aua backend listening on {}", cfg.bind_address);
    axum::serve(listener, app).await?;
    Ok(())
}
