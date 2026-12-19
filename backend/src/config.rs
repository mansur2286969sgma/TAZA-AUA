use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind_address: String,
    pub database_url: String,
    pub air_api_url: String,
    pub weather_api_url: String,
    pub collect_interval_min: u64,
    /// Local time offset used for "best time to walk" and hour-of-day stats (Kazakhstan = UTC+5).
    pub tz_offset_hours: i64,
    pub ai: Option<AiConfig>,
    pub ai_max_per_minute: usize,
    pub ai_max_per_client: usize,
    pub telegram_token: Option<String>,
    pub telegram_api_url: String,
    /// Public site address, used for links in Telegram messages.
    pub site_url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AiConfig {
    /// Any OpenAI-compatible endpoint: Gemini, OpenAI, Ollama (`http://ollama:11434/v1`), LM Studio...
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

fn var(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    var(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}

impl Config {
    pub fn from_env() -> Self {
        let ai = match (var("AI_BASE_URL"), var("AI_MODEL")) {
            (Some(base_url), Some(model)) => Some(AiConfig {
                base_url,
                api_key: var("AI_API_KEY"),
                model,
            }),
            _ => None,
        };
        Self {
            bind_address: var("BIND_ADDRESS").unwrap_or_else(|| "0.0.0.0:8081".into()),
            database_url: var("DATABASE_URL")
                .unwrap_or_else(|| "sqlite://data/taza-aua.sqlite?mode=rwc".into()),
            air_api_url: var("AIR_API_URL")
                .unwrap_or_else(|| "https://air-quality-api.open-meteo.com/v1/air-quality".into()),
            weather_api_url: var("WEATHER_API_URL")
                .unwrap_or_else(|| "https://api.open-meteo.com/v1/forecast".into()),
            collect_interval_min: parse("COLLECT_INTERVAL_MIN", 60u64).max(10),
            tz_offset_hours: parse("TZ_OFFSET_HOURS", 5i64),
            ai,
            ai_max_per_minute: parse("AI_MAX_PER_MINUTE", 20usize).max(1),
            ai_max_per_client: parse(
                "AI_MAX_PER_CLIENT_PER_MINUTE",
                crate::ai::DEFAULT_MAX_PER_CLIENT,
            )
            .max(1),
            telegram_token: var("TELEGRAM_BOT_TOKEN"),
            telegram_api_url: var("TELEGRAM_API_URL")
                .unwrap_or_else(|| "https://api.telegram.org".into()),
            site_url: var("SITE_URL").filter(|u| !u.contains("localhost")),
        }
    }
}
