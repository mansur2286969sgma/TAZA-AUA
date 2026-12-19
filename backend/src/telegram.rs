//! Optional Telegram bot: ask for the air in a city and get smog alerts.
//!
//! Enabled when `TELEGRAM_BOT_TOKEN` is set. Uses long polling (no public webhook needed),
//! so it also works on a home machine or behind NAT.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::time::Duration;

use chrono::{NaiveDateTime, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::{FromRow, SqlitePool};
use tokio::sync::Notify;

use crate::ai::AdviceContext;
use crate::analysis as an;
use crate::api::build_context;
use crate::aqi::Level;
use crate::db::{self, City};
use crate::lang::Lang;

pub const DEFAULT_THRESHOLD: i64 = 150;
pub const MAX_SUBSCRIPTIONS: i64 = 5;
/// Recovery message is sent only when AQI drops this far below the threshold (no flapping).
const RECOVERY_MARGIN: f64 = 25.0;
/// At most one smog alert per city and chat in this many hours.
const MIN_ALERT_GAP_HOURS: i64 = 6;

// ---------------------------------------------------------------------------
// Telegram Bot API client
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TgResponse<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
    error_code: Option<u16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<Message>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Message {
    pub chat: Chat,
    pub text: Option<String>,
    pub from: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Chat {
    pub id: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct User {
    pub language_code: Option<String>,
}

#[derive(Deserialize)]
struct Me {
    username: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TgError {
    /// The user blocked the bot or the chat no longer exists — stop writing to it.
    #[error("chat is gone: {0}")]
    Gone(String),
    #[error("telegram api: {0}")]
    Api(String),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

pub struct TelegramClient {
    client: Client,
    base: String,
}

impl TelegramClient {
    pub fn new(api_url: &str, token: &str) -> anyhow::Result<Self> {
        Ok(Self {
            // Must be longer than the long-polling timeout below.
            client: Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(40))
                .build()?,
            base: format!("{}/bot{}", api_url.trim_end_matches('/'), token),
        })
    }

    async fn call<T: DeserializeOwned>(&self, method: &str, body: Value) -> Result<T, TgError> {
        let response = self
            .client
            .post(format!("{}/{method}", self.base))
            .json(&body)
            .send()
            .await?;
        let payload: TgResponse<T> = response.json().await?;
        match (payload.ok, payload.result) {
            (true, Some(result)) => Ok(result),
            _ => {
                let description = payload.description.unwrap_or_default();
                let gone = payload.error_code == Some(403)
                    || description.contains("chat not found")
                    || description.contains("user is deactivated");
                Err(if gone {
                    TgError::Gone(description)
                } else {
                    TgError::Api(format!("{method}: {:?} {description}", payload.error_code))
                })
            }
        }
    }

    pub async fn username(&self) -> Result<String, TgError> {
        Ok(self.call::<Me>("getMe", json!({})).await?.username)
    }

    pub async fn updates(&self, offset: i64) -> Result<Vec<Update>, TgError> {
        self.call(
            "getUpdates",
            json!({ "offset": offset, "timeout": 25, "allowed_updates": ["message"] }),
        )
        .await
    }

    pub async fn send(&self, chat_id: i64, text: &str) -> Result<(), TgError> {
        self.call::<Value>(
            "sendMessage",
            json!({
                "chat_id": chat_id,
                "text": text,
                "parse_mode": "HTML",
                "link_preview_options": { "is_disabled": true }
            }),
        )
        .await
        .map(|_| ())
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Start(Option<String>),
    Help,
    Now(Option<String>),
    Subscribe(Option<String>),
    Unsubscribe(Option<String>),
    Stop,
    List,
    Threshold(Option<String>),
    Lang(Option<String>),
    Week(Option<String>),
    /// Free text — treated as a city name.
    Text(String),
    Unknown,
}

pub fn parse_command(text: &str) -> Command {
    let text = text.trim();
    let Some(rest) = text.strip_prefix('/') else {
        return Command::Text(text.to_owned());
    };
    let (name, arg) = match rest.split_once(char::is_whitespace) {
        Some((name, arg)) => (name, Some(arg.trim().to_owned()).filter(|a| !a.is_empty())),
        None => (rest, None),
    };
    // "/now@TazaAuaBot" in group chats
    let name = name.split('@').next().unwrap_or(name).to_lowercase();
    match name.as_str() {
        "start" => Command::Start(arg),
        "help" => Command::Help,
        "now" => Command::Now(arg),
        "subscribe" | "sub" => Command::Subscribe(arg),
        "unsubscribe" | "unsub" => Command::Unsubscribe(arg),
        "stop" => Command::Stop,
        "list" => Command::List,
        "threshold" => Command::Threshold(arg),
        "lang" => Command::Lang(arg),
        "week" => Command::Week(arg),
        _ => Command::Unknown,
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase().replace('ё', "е")
}

/// Exact match on slug / Russian / English name, then a unique prefix of 3+ letters.
pub fn find_city<'a>(cities: &'a [City], query: &str) -> Option<&'a City> {
    let q = normalize(query);
    let names = |c: &City| {
        [
            normalize(&c.slug),
            normalize(&c.name),
            normalize(&c.name_en),
            normalize(&c.name_kk),
        ]
    };
    if let Some(city) = cities.iter().find(|c| names(c).contains(&q)) {
        return Some(city);
    }
    if q.chars().count() < 3 {
        return None;
    }
    let mut matches = cities
        .iter()
        .filter(|c| names(c).iter().any(|n| n.starts_with(&q)));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn level_emoji(level: Level) -> &'static str {
    match level {
        Level::Good => "🟢",
        Level::Moderate => "🟡",
        Level::Sensitive => "🟠",
        Level::Unhealthy => "🔴",
        Level::VeryUnhealthy => "🟣",
        Level::Hazardous => "🟤",
    }
}

// ---------------------------------------------------------------------------
// Alert decision (pure, unit-tested)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Smog,
    Recovered,
}

pub fn decide_alert(
    alerting: bool,
    last_alert_at: Option<&str>,
    aqi: f64,
    threshold: f64,
    now: NaiveDateTime,
) -> Option<Alert> {
    if !alerting && aqi >= threshold {
        let recent = last_alert_at
            .and_then(|t| NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S").ok())
            .is_some_and(|t| now - t < chrono::Duration::hours(MIN_ALERT_GAP_HOURS));
        return (!recent).then_some(Alert::Smog);
    }
    if alerting && aqi < threshold - RECOVERY_MARGIN {
        return Some(Alert::Recovered);
    }
    None
}

// ---------------------------------------------------------------------------
// Bot logic
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, FromRow)]
struct ChatSettings {
    lang: String,
    threshold: i64,
}

#[derive(Debug, Clone, FromRow)]
struct SubscriptionRow {
    chat_id: i64,
    city_id: i64,
    alerting: i64,
    last_alert_at: Option<String>,
    threshold: i64,
    lang: String,
}

pub struct Bot {
    pub pool: SqlitePool,
    pub tz_offset: i64,
    pub site_url: Option<String>,
}

fn lang_of(code: &str) -> Lang {
    match code {
        "en" => Lang::En,
        "kk" => Lang::Kk,
        _ => Lang::Ru,
    }
}

fn lang_code(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "ru",
        Lang::En => "en",
        Lang::Kk => "kk",
    }
}

/// City name in the chat's language.
fn name_in(city: &City, lang: Lang) -> &str {
    match lang {
        Lang::En => &city.name_en,
        Lang::Kk if !city.name_kk.is_empty() => &city.name_kk,
        _ => &city.name,
    }
}

impl Bot {
    async fn ensure_chat(
        &self,
        chat_id: i64,
        language_code: Option<&str>,
    ) -> sqlx::Result<ChatSettings> {
        let lang = match language_code.map(|c| c.split('-').next().unwrap_or(c)) {
            Some("kk") => "kk",
            Some("ru" | "uk" | "be" | "ky" | "uz") | None => "ru",
            Some(_) => "en",
        };
        sqlx::query("INSERT OR IGNORE INTO tg_chats (chat_id, lang, threshold, created_at) VALUES (?, ?, ?, ?)")
            .bind(chat_id)
            .bind(lang)
            .bind(DEFAULT_THRESHOLD)
            .bind(Utc::now().to_rfc3339())
            .execute(&self.pool)
            .await?;
        sqlx::query_as("SELECT lang, threshold FROM tg_chats WHERE chat_id = ?")
            .bind(chat_id)
            .fetch_one(&self.pool)
            .await
    }

    async fn context(&self, city: &City, lang: Lang) -> sqlx::Result<AdviceContext> {
        let now = an::now_hour();
        let hours = db::hours(
            &self.pool,
            Some(city.id),
            &an::shift(&now, -25),
            &an::shift(&now, 24),
        )
        .await?;
        Ok(build_context(city, &hours, &now, self.tz_offset, lang))
    }

    fn city_link(&self, city: &City) -> Option<String> {
        self.site_url
            .as_deref()
            .map(|site| format!("{}/city/{}", site.trim_end_matches('/'), city.slug))
    }

    fn report(&self, city: &City, ctx: &AdviceContext, lang: Lang) -> String {
        let (Some(aqi), Some(level)) = (ctx.aqi_now, ctx.level_now) else {
            return match lang {
                Lang::Ru => format!("Для города {} пока нет данных.", ctx.city),
                Lang::En => format!("No data for {} yet.", ctx.city),
                Lang::Kk => format!("{} қаласы бойынша әзірге деректер жоқ.", ctx.city),
            };
        };
        let mut lines = vec![format!(
            "{} <b>{}</b>: AQI {aqi:.0} — {}",
            level_emoji(level),
            ctx.city,
            level.label_in(lang)
        )];
        let mut details = Vec::new();
        if let Some(pm) = ctx.pm25_now {
            details.push(format!(
                "PM2.5 {pm:.0} {}",
                lang.pick3("мкг/м³", "µg/m³", "мкг/м³")
            ));
        }
        if let Some(t) = ctx.temperature_c {
            details.push(format!("{t:.0}°C"));
        }
        if let Some(w) = ctx.wind_kmh {
            details.push(format!(
                "{} {w:.0} {}",
                lang.pick3("ветер", "wind", "жел"),
                lang.pick3("км/ч", "km/h", "км/сағ")
            ));
        }
        if !details.is_empty() {
            lines.push(details.join(" · "));
        }
        if let (Some(window), Some(w_aqi)) = (&ctx.best_window_local, ctx.best_window_aqi) {
            lines.push(match lang {
                Lang::Ru => format!("Лучшее время на улицу: {window} (AQI ≈ {w_aqi:.0})"),
                Lang::En => format!("Best time to go out: {window} (AQI ≈ {w_aqi:.0})"),
                Lang::Kk => format!("Далаға шығуға ең қолайлы уақыт: {window} (AQI ≈ {w_aqi:.0})"),
            });
        }
        if let Some(link) = self.city_link(city) {
            lines.push(link);
        }
        lines.join("\n")
    }

    fn help(lang: Lang, threshold: i64) -> String {
        match lang {
            Lang::Ru => format!(
                "👋 Это <b>Taza Aua</b> — бот о качестве воздуха в 18 городах Казахстана.\n\n\
                 /now Караганда — воздух сейчас\n\
                 /subscribe Караганда — присылать оповещения о смоге\n\
                 /list — мои подписки\n\
                 /week Караганда — итоги недели (подписчикам приходят по воскресеньям)\n\
                 /threshold {threshold} — порог оповещений по AQI (сейчас {threshold})\n\
                 /unsubscribe Караганда — отписаться, /stop — от всех\n\
                 /lang kk — қазақша, /lang en — English\n\n\
                 Можно просто написать название города."
            ),
            Lang::Kk => format!(
                "👋 Бұл — <b>Taza Aua</b>, Қазақстанның 18 қаласындағы ауа сапасы туралы бот.\n\n\
                 /now Қарағанды — қазіргі ауа\n\
                 /subscribe Қарағанды — түтін туралы хабарламалар алу\n\
                 /list — менің жазылымдарым\n\
                 /week Қарағанды — апта қорытындысы (жазылушыларға жексенбі сайын келеді)\n\
                 /threshold {threshold} — AQI бойынша хабарлама шегі (қазір {threshold})\n\
                 /unsubscribe Қарағанды — жазылымнан шығу, /stop — барлығынан\n\
                 /lang ru — русский, /lang en — English\n\n\
                 Қала атауын жай ғана жаза салуға болады."
            ),
            Lang::En => format!(
                "👋 This is <b>Taza Aua</b> — an air quality bot for 18 cities of Kazakhstan.\n\n\
                 /now Karaganda — air right now\n\
                 /subscribe Karaganda — get smog alerts\n\
                 /list — my subscriptions\n\
                 /week Karaganda — weekly summary (subscribers get it on Sundays)\n\
                 /threshold {threshold} — AQI alert threshold (now {threshold})\n\
                 /unsubscribe Karaganda — unsubscribe, /stop — from all\n\
                 /lang ru — русский, /lang kk — қазақша\n\n\
                 You can also just type a city name."
            ),
        }
    }

    fn city_not_found(lang: Lang, query: &str) -> String {
        match lang {
            Lang::Ru => format!(
                "Не нашёл город «{}». Доступны: Астана, Алматы, Шымкент, Караганда, Темиртау, Петропавловск, Павлодар, Экибастуз, Усть-Каменогорск, Семей, Актобе, Атырау, Актау, Уральск, Костанай, Кызылорда, Тараз, Жезказган.",
                html_escape(query)
            ),
            Lang::En => format!(
                "Could not find “{}”. Available: Astana, Almaty, Shymkent, Karaganda, Temirtau, Petropavlovsk, Pavlodar, Ekibastuz, Oskemen, Semey, Aktobe, Atyrau, Aktau, Oral, Kostanay, Kyzylorda, Taraz, Zhezkazgan.",
                html_escape(query)
            ),
            Lang::Kk => format!(
                "«{}» қаласы табылмады. Қолжетімді: Астана, Алматы, Шымкент, Қарағанды, Теміртау, Петропавл, Павлодар, Екібастұз, Өскемен, Семей, Ақтөбе, Атырау, Ақтау, Орал, Қостанай, Қызылорда, Тараз, Жезқазған.",
                html_escape(query)
            ),
        }
    }

    async fn subscriptions(&self, chat_id: i64) -> sqlx::Result<Vec<City>> {
        sqlx::query_as(
            "SELECT c.* FROM tg_subscriptions s JOIN cities c ON c.id = s.city_id
             WHERE s.chat_id = ? ORDER BY c.population DESC",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
    }

    async fn subscribe(
        &self,
        chat_id: i64,
        city: &City,
        lang: Lang,
        threshold: i64,
    ) -> anyhow::Result<String> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM tg_subscriptions WHERE chat_id = ?")
                .bind(chat_id)
                .fetch_one(&self.pool)
                .await?;
        let name = name_in(city, lang);
        let already = self
            .subscriptions(chat_id)
            .await?
            .iter()
            .any(|c| c.id == city.id);
        if !already && count >= MAX_SUBSCRIPTIONS {
            return Ok(match lang {
                Lang::Ru => format!(
                    "Можно подписаться максимум на {MAX_SUBSCRIPTIONS} городов. Отпишитесь от одного: /list"
                ),
                Lang::Kk => format!(
                    "Ең көбі {MAX_SUBSCRIPTIONS} қалаға жазылуға болады. Алдымен біреуінен шығыңыз: /list"
                ),
                Lang::En => format!(
                    "You can follow at most {MAX_SUBSCRIPTIONS} cities. Unsubscribe from one first: /list"
                ),
            });
        }
        sqlx::query("INSERT OR IGNORE INTO tg_subscriptions (chat_id, city_id, created_at) VALUES (?, ?, ?)")
            .bind(chat_id)
            .bind(city.id)
            .bind(Utc::now().to_rfc3339())
            .execute(&self.pool)
            .await?;
        let ctx = self.context(city, lang).await?;
        // Already smoggy: the user sees it in this reply, so the next message should be the recovery.
        let smog_now = ctx.aqi_now.is_some_and(|aqi| aqi >= threshold as f64);
        if smog_now && !already {
            sqlx::query("UPDATE tg_subscriptions SET alerting = 1, last_alert_at = ? WHERE chat_id = ? AND city_id = ?")
                .bind(Utc::now().naive_utc().format("%Y-%m-%dT%H:%M:%S").to_string())
                .bind(chat_id)
                .bind(city.id)
                .execute(&self.pool)
                .await?;
        }
        let head = match (lang, smog_now) {
            (Lang::Kk, false) => format!(
                "🔔 {name} қаласына жазылым қосылды. AQI {threshold} немесе одан жоғары болғанда және ауа қайта тазарғанда хабарлаймын."
            ),
            (Lang::Kk, true) => format!(
                "🔔 {name} қаласына жазылым қосылды. Қазір AQI сіздің шегіңізден ({threshold}) жоғары — ауа тазарғанда хабарлаймын."
            ),
            (Lang::Ru, false) => format!(
                "🔔 Подписка на город {name} включена. Пришлю сообщение, когда AQI поднимется до {threshold} и выше, и когда воздух снова станет чище."
            ),
            (Lang::Ru, true) => format!(
                "🔔 Подписка на город {name} включена. Сейчас AQI уже выше вашего порога ({threshold}) — напишу, когда воздух станет чище."
            ),
            (Lang::En, false) => format!(
                "🔔 Subscribed to {name}. I will message you when AQI reaches {threshold} or more, and again when the air clears up."
            ),
            (Lang::En, true) => format!(
                "🔔 Subscribed to {name}. AQI is already above your threshold ({threshold}) — I will tell you when the air clears up."
            ),
        };
        Ok(format!("{head}\n\n{}", self.report(city, &ctx, lang)))
    }

    /// Handles one incoming message and returns the reply text (HTML).
    pub async fn handle(
        &self,
        chat_id: i64,
        text: &str,
        language_code: Option<&str>,
    ) -> anyhow::Result<String> {
        let settings = self.ensure_chat(chat_id, language_code).await?;
        let lang = lang_of(&settings.lang);
        let cities = db::cities(&self.pool).await?;
        let usage = |ru: &str, en: &str, kk: &str| lang.pick3(ru, en, kk).to_owned();

        Ok(match parse_command(text) {
            Command::Start(Some(arg)) => match find_city(&cities, &arg) {
                // Deep link from the website: t.me/<bot>?start=<city-slug>
                Some(city) => {
                    self.subscribe(chat_id, city, lang, settings.threshold)
                        .await?
                }
                None => Self::help(lang, settings.threshold),
            },
            Command::Start(None) | Command::Help => Self::help(lang, settings.threshold),
            Command::Now(arg) => {
                let targets: Vec<City> = match arg {
                    Some(q) => match find_city(&cities, &q) {
                        Some(c) => vec![c.clone()],
                        None => return Ok(Self::city_not_found(lang, &q)),
                    },
                    None => self.subscriptions(chat_id).await?,
                };
                if targets.is_empty() {
                    return Ok(usage(
                        "Напишите город: /now Караганда",
                        "Type a city: /now Karaganda",
                        "Қаланы жазыңыз: /now Қарағанды",
                    ));
                }
                let mut parts = Vec::new();
                for city in &targets {
                    parts.push(self.report(city, &self.context(city, lang).await?, lang));
                }
                parts.join("\n\n")
            }
            Command::Text(q) => match find_city(&cities, &q) {
                Some(city) => {
                    let report = self.report(city, &self.context(city, lang).await?, lang);
                    let hint = match lang {
                        Lang::Ru => format!("Оповещения о смоге: /subscribe {}", city.slug),
                        Lang::En => format!("Smog alerts: /subscribe {}", city.slug),
                        Lang::Kk => format!("Түтін туралы хабарламалар: /subscribe {}", city.slug),
                    };
                    format!("{report}\n\n{hint}")
                }
                None => Self::city_not_found(lang, &q),
            },
            Command::Subscribe(None) => usage(
                "Напишите город: /subscribe Караганда",
                "Type a city: /subscribe Karaganda",
                "Қаланы жазыңыз: /subscribe Қарағанды",
            ),
            Command::Subscribe(Some(q)) => match find_city(&cities, &q) {
                Some(city) => {
                    self.subscribe(chat_id, city, lang, settings.threshold)
                        .await?
                }
                None => Self::city_not_found(lang, &q),
            },
            Command::Unsubscribe(None) => usage(
                "Напишите город: /unsubscribe Караганда",
                "Type a city: /unsubscribe Karaganda",
                "Қаланы жазыңыз: /unsubscribe Қарағанды",
            ),
            Command::Unsubscribe(Some(q)) => match find_city(&cities, &q) {
                Some(city) => {
                    sqlx::query("DELETE FROM tg_subscriptions WHERE chat_id = ? AND city_id = ?")
                        .bind(chat_id)
                        .bind(city.id)
                        .execute(&self.pool)
                        .await?;
                    let name = name_in(city, lang);
                    match lang {
                        Lang::Ru => format!("🔕 Отписал от города {name}."),
                        Lang::En => format!("🔕 Unsubscribed from {name}."),
                        Lang::Kk => format!("🔕 {name} қаласынан жазылым алынды."),
                    }
                }
                None => Self::city_not_found(lang, &q),
            },
            Command::Stop => {
                sqlx::query("DELETE FROM tg_subscriptions WHERE chat_id = ?")
                    .bind(chat_id)
                    .execute(&self.pool)
                    .await?;
                usage(
                    "🔕 Все подписки отключены.",
                    "🔕 All subscriptions are off.",
                    "🔕 Барлық жазылымдар өшірілді.",
                )
            }
            Command::List => {
                let subs = self.subscriptions(chat_id).await?;
                if subs.is_empty() {
                    usage(
                        "Подписок нет. Добавьте: /subscribe Караганда",
                        "No subscriptions. Add one: /subscribe Karaganda",
                        "Жазылымдар жоқ. Қосу: /subscribe Қарағанды",
                    )
                } else {
                    let names: Vec<String> = subs
                        .iter()
                        .map(|c| format!("• {} (/unsubscribe {})", name_in(c, lang), c.slug))
                        .collect();
                    match lang {
                        Lang::Kk => format!(
                            "Сіздің қалаларыңыз (AQI шегі {}):\n{}",
                            settings.threshold,
                            names.join("\n")
                        ),
                        Lang::Ru => format!(
                            "Ваши города (порог AQI {}):\n{}",
                            settings.threshold,
                            names.join("\n")
                        ),
                        Lang::En => format!(
                            "Your cities (AQI threshold {}):\n{}",
                            settings.threshold,
                            names.join("\n")
                        ),
                    }
                }
            }
            Command::Threshold(arg) => match arg.and_then(|a| a.parse::<i64>().ok()) {
                Some(value) if (51..=300).contains(&value) => {
                    sqlx::query("UPDATE tg_chats SET threshold = ? WHERE chat_id = ?")
                        .bind(value)
                        .bind(chat_id)
                        .execute(&self.pool)
                        .await?;
                    sqlx::query("UPDATE tg_subscriptions SET alerting = 0 WHERE chat_id = ?")
                        .bind(chat_id)
                        .execute(&self.pool)
                        .await?;
                    match lang {
                        Lang::Ru => {
                            format!("Готово: оповещу, когда AQI будет {value} и выше.")
                        }
                        Lang::Kk => {
                            format!("Дайын: AQI {value} немесе одан жоғары болғанда хабарлаймын.")
                        }
                        Lang::En => {
                            format!("Done: I will alert you when AQI is {value} or higher.")
                        }
                    }
                }
                _ => match lang {
                    Lang::Kk => format!(
                        "51-ден 300-ге дейінгі санды көрсетіңіз, мысалы /threshold 100 (сезімтал топтарға зиянды) немесе /threshold 150 (зиянды). Қазір: {}.",
                        settings.threshold
                    ),
                    Lang::Ru => format!(
                        "Укажите число от 51 до 300, например /threshold 100 (умеренно → вредно для чувствительных) или /threshold 150 (вредно). Сейчас: {}.",
                        settings.threshold
                    ),
                    Lang::En => format!(
                        "Give a number from 51 to 300, e.g. /threshold 100 (sensitive groups) or /threshold 150 (unhealthy). Now: {}.",
                        settings.threshold
                    ),
                },
            },
            Command::Lang(arg) => {
                let new = match arg.as_deref().map(normalize).as_deref() {
                    Some("en" | "english") => Lang::En,
                    Some("ru" | "русский" | "рус") => Lang::Ru,
                    Some("kk" | "kz" | "қаз" | "қазақша" | "казахский") => {
                        Lang::Kk
                    }
                    _ => {
                        return Ok(usage(
                            "Используйте /lang ru, /lang kk или /lang en",
                            "Use /lang ru, /lang kk or /lang en",
                            "/lang ru, /lang kk немесе /lang en деп жазыңыз",
                        ));
                    }
                };
                let code = lang_code(new);
                sqlx::query("UPDATE tg_chats SET lang = ? WHERE chat_id = ?")
                    .bind(code)
                    .bind(chat_id)
                    .execute(&self.pool)
                    .await?;
                Self::help(new, settings.threshold)
            }
            Command::Week(arg) => {
                let targets: Vec<City> = match arg {
                    Some(q) => match find_city(&cities, &q) {
                        Some(c) => vec![c.clone()],
                        None => return Ok(Self::city_not_found(lang, &q)),
                    },
                    None => self.subscriptions(chat_id).await?,
                };
                if targets.is_empty() {
                    return Ok(usage(
                        "Напишите город: /week Караганда",
                        "Type a city: /week Karaganda",
                        "Қаланы жазыңыз: /week Қарағанды",
                    ));
                }
                self.weekly_text(&targets, lang).await?
            }
            Command::Unknown => usage(
                "Не знаю такую команду. /help — список команд.",
                "Unknown command. /help lists the commands.",
                "Мұндай команда жоқ. /help — командалар тізімі.",
            ),
        })
    }

    /// Checks every subscription against fresh data and returns the messages to send.
    /// State (alerting flag, last alert time) is updated here; delivery is up to the caller.
    pub async fn pending_alerts(&self) -> anyhow::Result<Vec<(i64, String)>> {
        let rows: Vec<SubscriptionRow> = sqlx::query_as(
            "SELECT s.chat_id, s.city_id, s.alerting, s.last_alert_at, c.threshold, c.lang
             FROM tg_subscriptions s JOIN tg_chats c ON c.chat_id = s.chat_id",
        )
        .fetch_all(&self.pool)
        .await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let cities: HashMap<i64, City> = db::cities(&self.pool)
            .await?
            .into_iter()
            .map(|c| (c.id, c))
            .collect();
        let mut contexts: HashMap<(i64, Lang), AdviceContext> = HashMap::new();
        let now = Utc::now().naive_utc();
        let mut out = Vec::new();

        for row in rows {
            let Some(city) = cities.get(&row.city_id) else {
                continue;
            };
            let lang = lang_of(&row.lang);
            let ctx = match contexts.entry((city.id, lang)) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(v) => v.insert(self.context(city, lang).await?),
            };
            let ctx = &*ctx;
            let Some(aqi) = ctx.aqi_now else { continue };
            let decision = decide_alert(
                row.alerting != 0,
                row.last_alert_at.as_deref(),
                aqi,
                row.threshold as f64,
                now,
            );
            let Some(alert) = decision else { continue };
            crate::metrics::METRICS.inc(
                "taza_aua_telegram_alerts_total",
                if alert == Alert::Smog {
                    "smog"
                } else {
                    "recovered"
                },
            );

            let text = match (alert, lang) {
                (Alert::Smog, Lang::Kk) => format!(
                    "⚠️ <b>{} қаласында түтін</b>\nAQI {aqi:.0} дейін көтерілді (сіздің шегіңіз {}).\n\n{}\n\nЖазылымнан шығу: /unsubscribe {}",
                    ctx.city,
                    row.threshold,
                    self.report(city, ctx, lang),
                    city.slug
                ),
                (Alert::Smog, Lang::Ru) => format!(
                    "⚠️ <b>Смог в городе {}</b>\nAQI поднялся до {aqi:.0} (ваш порог {}).\n\n{}\n\nОтписаться: /unsubscribe {}",
                    ctx.city,
                    row.threshold,
                    self.report(city, ctx, lang),
                    city.slug
                ),
                (Alert::Smog, Lang::En) => format!(
                    "⚠️ <b>Smog in {}</b>\nAQI rose to {aqi:.0} (your threshold {}).\n\n{}\n\nUnsubscribe: /unsubscribe {}",
                    ctx.city,
                    row.threshold,
                    self.report(city, ctx, lang),
                    city.slug
                ),
                (Alert::Recovered, Lang::Kk) => {
                    format!("✅ {} қаласында ауа тазарды: AQI {aqi:.0}.", ctx.city)
                }
                (Alert::Recovered, Lang::Ru) => {
                    format!("✅ В городе {} воздух стал чище: AQI {aqi:.0}.", ctx.city)
                }
                (Alert::Recovered, Lang::En) => {
                    format!("✅ The air in {} has cleared up: AQI {aqi:.0}.", ctx.city)
                }
            };
            let (alerting, stamp) = match alert {
                Alert::Smog => (1, Some(now.format("%Y-%m-%dT%H:%M:%S").to_string())),
                Alert::Recovered => (0, row.last_alert_at.clone()),
            };
            sqlx::query("UPDATE tg_subscriptions SET alerting = ?, last_alert_at = ? WHERE chat_id = ? AND city_id = ?")
                .bind(alerting)
                .bind(stamp)
                .bind(row.chat_id)
                .bind(row.city_id)
                .execute(&self.pool)
                .await?;
            out.push((row.chat_id, text));
        }
        Ok(out)
    }

    async fn weekly_text(&self, cities: &[City], lang: Lang) -> sqlx::Result<String> {
        let mut parts = Vec::new();
        for city in cities {
            let report = crate::weekly::compute(&self.pool, city, self.tz_offset).await?;
            let name = name_in(city, lang);
            parts.push(format!(
                "📅 <b>{name}</b>\n{}",
                crate::weekly::rules_text(&report, lang)
            ));
        }
        Ok(parts.join("\n\n"))
    }

    /// One weekly message per chat, covering all of its cities.
    pub async fn weekly_messages(&self) -> anyhow::Result<Vec<(i64, String)>> {
        let chats: Vec<(i64, String)> = sqlx::query_as(
            "SELECT DISTINCT c.chat_id, c.lang FROM tg_chats c JOIN tg_subscriptions s ON s.chat_id = c.chat_id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::new();
        for (chat_id, lang) in chats {
            let lang = lang_of(&lang);
            let cities = self.subscriptions(chat_id).await?;
            let head = lang.pick3("🗓 Итоги недели", "🗓 Weekly summary", "🗓 Апта қорытындысы");
            out.push((
                chat_id,
                format!("{head}\n\n{}", self.weekly_text(&cities, lang).await?),
            ));
        }
        Ok(out)
    }

    async fn forget_chat(&self, chat_id: i64) {
        let result = async {
            sqlx::query("DELETE FROM tg_subscriptions WHERE chat_id = ?")
                .bind(chat_id)
                .execute(&self.pool)
                .await?;
            sqlx::query("DELETE FROM tg_chats WHERE chat_id = ?")
                .bind(chat_id)
                .execute(&self.pool)
                .await
        }
        .await;
        if let Err(e) = result {
            tracing::warn!(chat_id, "could not forget chat: {e}");
        }
    }

    async fn deliver(&self, tg: &TelegramClient, chat_id: i64, text: &str) {
        let metric = "taza_aua_telegram_messages_total";
        match tg.send(chat_id, text).await {
            Ok(()) => crate::metrics::METRICS.inc(metric, "sent"),
            Err(TgError::Gone(reason)) => {
                crate::metrics::METRICS.inc(metric, "chat_gone");
                tracing::info!(chat_id, "chat gone ({reason}) — removing its subscriptions");
                self.forget_chat(chat_id).await;
            }
            Err(e) => {
                crate::metrics::METRICS.inc(metric, "error");
                tracing::warn!(chat_id, "send failed: {e}");
            }
        }
    }
}

/// Next Sunday 20:00 Kazakhstan time (15:00 UTC) strictly after `now`.
pub fn next_weekly_send(now: chrono::DateTime<Utc>) -> chrono::DateTime<Utc> {
    use chrono::{Datelike, Duration as D, TimeZone};
    let days_to_sunday = (7 - now.weekday().num_days_from_sunday()) % 7;
    let date = now.date_naive() + D::days(days_to_sunday as i64);
    let at = Utc.from_utc_datetime(&date.and_hms_opt(15, 0, 0).expect("valid time"));
    if at > now { at } else { at + D::days(7) }
}

/// Starts long polling and the alert loop (woken after every collector run).
pub fn spawn(bot: Arc<Bot>, tg: Arc<TelegramClient>, collected: Arc<Notify>) {
    let (poll_bot, poll_tg) = (bot.clone(), tg.clone());
    tokio::spawn(async move {
        let mut offset = 0;
        loop {
            match poll_tg.updates(offset).await {
                Ok(updates) => {
                    for update in updates {
                        offset = update.update_id + 1;
                        let Some(message) = update.message else {
                            continue;
                        };
                        let Some(text) = message.text.as_deref() else {
                            continue;
                        };
                        let lang = message
                            .from
                            .as_ref()
                            .and_then(|u| u.language_code.as_deref());
                        match poll_bot.handle(message.chat.id, text, lang).await {
                            Ok(reply) => poll_bot.deliver(&poll_tg, message.chat.id, &reply).await,
                            Err(e) => tracing::error!("bot handler failed: {e:#}"),
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("telegram polling failed: {e}");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    });

    let (week_bot, week_tg) = (bot.clone(), tg.clone());
    tokio::spawn(async move {
        loop {
            let at = next_weekly_send(Utc::now());
            let wait = (at - Utc::now()).to_std().unwrap_or_default();
            tracing::info!("next weekly Telegram summary at {at}");
            tokio::time::sleep(wait).await;
            match week_bot.weekly_messages().await {
                Ok(messages) => {
                    tracing::info!(count = messages.len(), "sending weekly summaries");
                    for (chat_id, text) in messages {
                        week_bot.deliver(&week_tg, chat_id, &text).await;
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
                Err(e) => tracing::error!("weekly summary failed: {e:#}"),
            }
        }
    });

    tokio::spawn(async move {
        loop {
            collected.notified().await;
            match bot.pending_alerts().await {
                Ok(alerts) => {
                    if !alerts.is_empty() {
                        tracing::info!(count = alerts.len(), "sending telegram alerts");
                    }
                    for (chat_id, text) in alerts {
                        bot.deliver(&tg, chat_id, &text).await;
                        tokio::time::sleep(Duration::from_millis(50)).await; // stay far below Telegram limits
                    }
                }
                Err(e) => tracing::error!("alert check failed: {e:#}"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse_command("/start"), Command::Start(None));
        assert_eq!(
            parse_command("/start karaganda"),
            Command::Start(Some("karaganda".into()))
        );
        assert_eq!(
            parse_command("/now@TazaAuaBot  Алматы "),
            Command::Now(Some("Алматы".into()))
        );
        assert_eq!(
            parse_command("/SUB Астана"),
            Command::Subscribe(Some("Астана".into()))
        );
        assert_eq!(parse_command("/threshold"), Command::Threshold(None));
        assert_eq!(
            parse_command("Караганда"),
            Command::Text("Караганда".into())
        );
        assert_eq!(
            parse_command("/week астана"),
            Command::Week(Some("астана".into()))
        );
        assert_eq!(parse_command("/dance"), Command::Unknown);
    }

    fn city(id: i64, slug: &str, name: &str, name_en: &str) -> City {
        City {
            id,
            slug: slug.into(),
            name: name.into(),
            name_en: name_en.into(),
            region: String::new(),
            region_en: String::new(),
            name_kk: String::new(),
            region_kk: String::new(),
            lat: 0.0,
            lon: 0.0,
            population: 0,
            last_collected_at: None,
        }
    }

    #[test]
    fn finds_cities_by_any_name_and_unique_prefix() {
        let cities = vec![
            city(1, "astana", "Астана", "Astana"),
            city(2, "aktau", "Актау", "Aktau"),
            city(3, "aktobe", "Актобе", "Aktobe"),
            city(4, "semey", "Семей", "Semey"),
        ];
        assert_eq!(find_city(&cities, "АСТАНА").unwrap().id, 1);
        assert_eq!(find_city(&cities, "aktobe").unwrap().id, 3);
        assert_eq!(find_city(&cities, "Сем").unwrap().id, 4);
        assert_eq!(
            find_city(&cities, "семёй").unwrap().id,
            4,
            "ё is treated as е"
        );
        assert!(find_city(&cities, "Акт").is_none(), "ambiguous prefix");
        assert!(find_city(&cities, "Ас").is_none(), "too short");
        assert!(find_city(&cities, "Москва").is_none());
        let mut kk = cities.clone();
        kk[3].name_kk = "Семей".into();
        kk[0].name_kk = "Астана".into();
        kk[1].name_kk = "Ақтау".into();
        assert_eq!(
            find_city(&kk, "ақтау").unwrap().id,
            2,
            "Kazakh name with Kazakh letters"
        );
    }

    #[test]
    fn alert_fires_once_and_recovers_with_margin() {
        let now = at("2026-12-19T12:00:00");
        assert_eq!(
            decide_alert(false, None, 160.0, 150.0, now),
            Some(Alert::Smog)
        );
        assert_eq!(decide_alert(false, None, 149.0, 150.0, now), None);
        // already alerting: no repeats while it stays high, no recovery right below the threshold
        assert_eq!(decide_alert(true, None, 200.0, 150.0, now), None);
        assert_eq!(decide_alert(true, None, 140.0, 150.0, now), None);
        assert_eq!(
            decide_alert(true, None, 120.0, 150.0, now),
            Some(Alert::Recovered)
        );
    }

    #[test]
    fn alert_respects_minimum_gap() {
        let now = at("2026-12-19T12:00:00");
        assert_eq!(
            decide_alert(false, Some("2026-12-19T09:00:00"), 180.0, 150.0, now),
            None
        );
        assert_eq!(
            decide_alert(false, Some("2026-12-19T05:00:00"), 180.0, 150.0, now),
            Some(Alert::Smog)
        );
    }

    #[test]
    fn weekly_send_is_next_sunday_evening_in_kazakhstan() {
        use chrono::TimeZone;
        let utc = |s: &str| {
            Utc.from_utc_datetime(&NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap())
        };
        // 2026-12-19 is a Saturday.
        assert_eq!(
            next_weekly_send(utc("2026-12-19T12:00:00")),
            utc("2026-12-20T15:00:00")
        );
        assert_eq!(
            next_weekly_send(utc("2026-12-20T14:59:00")),
            utc("2026-12-20T15:00:00")
        );
        assert_eq!(
            next_weekly_send(utc("2026-12-20T15:00:00")),
            utc("2026-12-27T15:00:00")
        );
        assert_eq!(
            next_weekly_send(utc("2026-12-21T00:00:00")),
            utc("2026-12-27T15:00:00")
        );
    }

    #[test]
    fn escapes_user_input() {
        assert_eq!(html_escape("<b>&</b>"), "&lt;b&gt;&amp;&lt;/b&gt;");
    }
}
