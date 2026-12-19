//! Telegram bot: command handling, alerts and the HTTP glue against a fake Bot API.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::routing::post;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use taza_aua_backend::analysis::{now_hour, shift};
use taza_aua_backend::db;
use taza_aua_backend::openmeteo::HourRow;
use taza_aua_backend::telegram::{self, Bot, TelegramClient};
use tokio::sync::Notify;

const KARAGANDA: i64 = 4;
const CHAT: i64 = 42;

/// Fills the last day and the next day for a city with a constant AQI.
async fn set_aqi(pool: &SqlitePool, city_id: i64, aqi: f64) {
    let now = now_hour();
    let rows: Vec<HourRow> = (-25..24)
        .map(|i| HourRow {
            ts: shift(&now, i),
            pm2_5: Some(aqi / 2.0),
            us_aqi: Some(aqi),
            temperature: Some(-18.0),
            wind_speed: Some(3.0),
            ..Default::default()
        })
        .collect();
    db::upsert_hours(pool, city_id, &rows).await.unwrap();
}

async fn bot() -> Bot {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    set_aqi(&pool, KARAGANDA, 180.0).await;
    Bot {
        pool,
        tz_offset: 5,
        site_url: Some("https://taza.example".into()),
    }
}

#[tokio::test]
async fn start_and_help() {
    let bot = bot().await;
    let reply = bot.handle(CHAT, "/start", Some("ru")).await.unwrap();
    assert!(reply.contains("/subscribe"), "{reply}");
    let reply = bot.handle(7, "/start", Some("de")).await.unwrap();
    assert!(
        reply.contains("air quality bot"),
        "non-Russian users get English: {reply}"
    );
}

#[tokio::test]
async fn city_name_as_text_returns_a_report() {
    let bot = bot().await;
    let reply = bot.handle(CHAT, "караганда", None).await.unwrap();
    assert!(reply.contains("<b>Караганда</b>: AQI 180"), "{reply}");
    assert!(
        reply.contains("−18°C") || reply.contains("-18°C"),
        "{reply}"
    );
    assert!(
        reply.contains("https://taza.example/city/karaganda"),
        "{reply}"
    );
    assert!(reply.contains("/subscribe karaganda"), "{reply}");

    let reply = bot.handle(CHAT, "<script>", None).await.unwrap();
    assert!(
        reply.contains("&lt;script&gt;"),
        "user input is escaped: {reply}"
    );
}

#[tokio::test]
async fn subscribe_list_unsubscribe_and_limit() {
    let bot = bot().await;
    let reply = bot
        .handle(CHAT, "/subscribe Караганда", None)
        .await
        .unwrap();
    assert!(
        reply.contains("Подписка на город Караганда включена"),
        "{reply}"
    );
    let reply = bot.handle(CHAT, "/list", None).await.unwrap();
    assert!(
        reply.contains("Караганда") && reply.contains("порог AQI 150"),
        "{reply}"
    );

    for city in ["astana", "almaty", "shymkent", "temirtau"] {
        bot.handle(CHAT, &format!("/sub {city}"), None)
            .await
            .unwrap();
    }
    let reply = bot.handle(CHAT, "/sub pavlodar", None).await.unwrap();
    assert!(reply.contains("максимум на 5"), "{reply}");

    let reply = bot
        .handle(CHAT, "/unsubscribe karaganda", None)
        .await
        .unwrap();
    assert!(reply.contains("Отписал"), "{reply}");
    let reply = bot.handle(CHAT, "/stop", None).await.unwrap();
    assert!(reply.contains("отключены"), "{reply}");
    let reply = bot.handle(CHAT, "/list", None).await.unwrap();
    assert!(reply.contains("Подписок нет"), "{reply}");
}

#[tokio::test]
async fn subscribing_during_smog_skips_the_duplicate_alert() {
    let bot = bot().await; // AQI 180
    let reply = bot
        .handle(CHAT, "/subscribe karaganda", None)
        .await
        .unwrap();
    assert!(reply.contains("уже выше вашего порога"), "{reply}");
    assert!(
        bot.pending_alerts().await.unwrap().is_empty(),
        "the user already saw the smog"
    );
    set_aqi(&bot.pool, KARAGANDA, 50.0).await;
    let alerts = bot.pending_alerts().await.unwrap();
    assert!(alerts[0].1.contains("воздух стал чище"));
}

#[tokio::test]
async fn deep_link_from_the_website_subscribes() {
    let bot = bot().await;
    let reply = bot.handle(CHAT, "/start karaganda", None).await.unwrap();
    assert!(reply.contains("Подписка на город Караганда"), "{reply}");
}

#[tokio::test]
async fn language_and_threshold_settings() {
    let bot = bot().await;
    let reply = bot.handle(CHAT, "/lang en", None).await.unwrap();
    assert!(reply.contains("air quality bot"), "{reply}");
    let reply = bot.handle(CHAT, "/now karaganda", None).await.unwrap();
    assert!(
        reply.contains("<b>Karaganda</b>: AQI 180 — Unhealthy"),
        "{reply}"
    );

    let reply = bot.handle(CHAT, "/threshold 5", None).await.unwrap();
    assert!(reply.contains("from 51 to 300"), "{reply}");
    let reply = bot.handle(CHAT, "/threshold 100", None).await.unwrap();
    assert!(reply.contains("AQI is 100 or higher"), "{reply}");
}

#[tokio::test]
async fn alerts_fire_once_then_recover() {
    let bot = bot().await;
    set_aqi(&bot.pool, KARAGANDA, 60.0).await;
    bot.handle(CHAT, "/subscribe karaganda", None)
        .await
        .unwrap();
    assert!(
        bot.pending_alerts().await.unwrap().is_empty(),
        "clean air — nothing to send"
    );

    set_aqi(&bot.pool, KARAGANDA, 180.0).await;

    let alerts = bot.pending_alerts().await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].0, CHAT);
    assert!(
        alerts[0].1.contains("Смог в городе Караганда"),
        "{}",
        alerts[0].1
    );

    assert!(
        bot.pending_alerts().await.unwrap().is_empty(),
        "no repeated alert while still smoggy"
    );

    set_aqi(&bot.pool, KARAGANDA, 140.0).await;
    assert!(
        bot.pending_alerts().await.unwrap().is_empty(),
        "no recovery right below the threshold"
    );

    set_aqi(&bot.pool, KARAGANDA, 60.0).await;
    let alerts = bot.pending_alerts().await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].1.contains("воздух стал чище"), "{}", alerts[0].1);

    // Smog comes back quickly: the 6-hour gap prevents spamming.
    set_aqi(&bot.pool, KARAGANDA, 190.0).await;
    assert!(bot.pending_alerts().await.unwrap().is_empty());
}

#[tokio::test]
async fn week_command_and_sunday_messages() {
    let bot = bot().await;
    let reply = bot.handle(CHAT, "/week Караганда", None).await.unwrap();
    assert!(reply.contains("📅 <b>Караганда</b>"), "{reply}");
    assert!(
        reply.contains("Неделя") || reply.contains("мало данных"),
        "{reply}"
    );

    assert!(
        bot.weekly_messages().await.unwrap().is_empty(),
        "no subscribers yet"
    );
    bot.handle(CHAT, "/subscribe karaganda", None)
        .await
        .unwrap();
    bot.handle(CHAT, "/subscribe astana", None).await.unwrap();
    let messages = bot.weekly_messages().await.unwrap();
    assert_eq!(messages.len(), 1, "one message per chat");
    assert!(messages[0].1.starts_with("🗓 Итоги недели"));
    assert!(messages[0].1.contains("Караганда") && messages[0].1.contains("Астана"));
}

#[tokio::test]
async fn kazakh_speaking_user_gets_everything_in_kazakh() {
    let bot = bot().await;
    const KK_CHAT: i64 = 77;
    // Telegram reports language_code "kk" → the bot answers in Kazakh from the first message.
    let reply = bot.handle(KK_CHAT, "/start", Some("kk")).await.unwrap();
    assert!(reply.contains("Бұл — <b>Taza Aua</b>"), "{reply}");

    let reply = bot.handle(KK_CHAT, "Қарағанды", None).await.unwrap();
    assert!(
        reply.contains("<b>Қарағанды</b>: AQI 180 — Зиянды"),
        "{reply}"
    );
    assert!(
        reply.contains("км/сағ") && reply.contains("Түтін туралы хабарламалар"),
        "{reply}"
    );

    set_aqi(&bot.pool, KARAGANDA, 60.0).await;
    let reply = bot
        .handle(KK_CHAT, "/subscribe Қарағанды", None)
        .await
        .unwrap();
    assert!(
        reply.contains("Қарағанды қаласына жазылым қосылды"),
        "{reply}"
    );
    set_aqi(&bot.pool, KARAGANDA, 190.0).await;
    let alerts = bot.pending_alerts().await.unwrap();
    assert!(
        alerts[0].1.contains("Қарағанды қаласында түтін"),
        "{}",
        alerts[0].1
    );

    let reply = bot.handle(KK_CHAT, "/week", None).await.unwrap();
    assert!(reply.contains("📅 <b>Қарағанды</b>"), "{reply}");
    let reply = bot.handle(KK_CHAT, "/list", None).await.unwrap();
    assert!(reply.contains("Сіздің қалаларыңыз"), "{reply}");

    // Switching languages works both ways.
    let reply = bot.handle(CHAT, "/lang қазақша", None).await.unwrap();
    assert!(reply.contains("Бұл — <b>Taza Aua</b>"), "{reply}");
    let reply = bot.handle(CHAT, "/lang ru", None).await.unwrap();
    assert!(
        reply.contains("Это <b>Taza Aua</b>") && reply.contains("/lang kk — қазақша"),
        "{reply}"
    );
}

// ---------------------------------------------------------------------------
// HTTP glue against a fake Telegram Bot API
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct FakeTelegram {
    sent: Arc<Mutex<Vec<Value>>>,
    updates_served: Arc<Mutex<bool>>,
    blocked: bool,
}

async fn fake_api(fake: FakeTelegram) -> String {
    let app = axum::Router::new()
        .route(
            "/botTOKEN/getMe",
            post(|| async { Json(json!({"ok": true, "result": {"id": 1, "is_bot": true, "username": "TazaAuaBot"}})) }),
        )
        .route(
            "/botTOKEN/getUpdates",
            post(|State(f): State<FakeTelegram>| async move {
                let first = !std::mem::replace(&mut *f.updates_served.lock().unwrap(), true);
                let result = if first {
                    json!([{ "update_id": 100, "message": {
                        "message_id": 1, "date": 0, "chat": {"id": CHAT, "type": "private"},
                        "from": {"id": CHAT, "is_bot": false, "first_name": "M", "language_code": "ru"},
                        "text": "/subscribe Караганда" } }])
                } else {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    json!([])
                };
                Json(json!({"ok": true, "result": result}))
            }),
        )
        .route(
            "/botTOKEN/sendMessage",
            post(|State(f): State<FakeTelegram>, Json(body): Json<Value>| async move {
                f.sent.lock().unwrap().push(body);
                if f.blocked {
                    Json(json!({"ok": false, "error_code": 403, "description": "Forbidden: bot was blocked by the user"}))
                } else {
                    Json(json!({"ok": true, "result": {"message_id": 2}}))
                }
            }),
        )
        .with_state(fake);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn wait_for(cond: impl Fn() -> bool) {
    for _ in 0..100 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    panic!("condition not met in time");
}

#[tokio::test]
async fn polling_replies_and_alert_loop_sends() {
    let fake = FakeTelegram::default();
    let url = fake_api(fake.clone()).await;
    let tg = Arc::new(TelegramClient::new(&url, "TOKEN").unwrap());
    assert_eq!(tg.username().await.unwrap(), "TazaAuaBot");

    let bot = Arc::new(bot().await);
    set_aqi(&bot.pool, KARAGANDA, 60.0).await;
    let collected = Arc::new(Notify::new());
    telegram::spawn(bot.clone(), tg, collected.clone());

    // The update is answered…
    wait_for(|| !fake.sent.lock().unwrap().is_empty()).await;
    let first = fake.sent.lock().unwrap()[0].clone();
    assert_eq!(first["chat_id"], CHAT);
    assert_eq!(first["parse_mode"], "HTML");
    assert!(
        first["text"]
            .as_str()
            .unwrap()
            .contains("Подписка на город Караганда")
    );

    // …and when smog arrives, the next collector run triggers the alert.
    set_aqi(&bot.pool, KARAGANDA, 180.0).await;
    collected.notify_one();
    wait_for(|| fake.sent.lock().unwrap().len() >= 2).await;
    let alert = fake.sent.lock().unwrap()[1].clone();
    assert!(
        alert["text"]
            .as_str()
            .unwrap()
            .contains("Смог в городе Караганда")
    );
}

#[tokio::test]
async fn blocked_chat_is_forgotten() {
    let fake = FakeTelegram {
        blocked: true,
        ..Default::default()
    };
    let url = fake_api(fake.clone()).await;
    let tg = Arc::new(TelegramClient::new(&url, "TOKEN").unwrap());
    let bot = Arc::new(bot().await);
    telegram::spawn(bot.clone(), tg, Arc::new(Notify::new()));

    wait_for(|| !fake.sent.lock().unwrap().is_empty()).await;
    let pool = bot.pool.clone();
    for _ in 0..50 {
        let chats: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tg_chats")
            .fetch_one(&pool)
            .await
            .unwrap();
        if chats == 0 {
            let subs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tg_subscriptions")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(subs, 0);
            return;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    panic!("blocked chat was not removed");
}
