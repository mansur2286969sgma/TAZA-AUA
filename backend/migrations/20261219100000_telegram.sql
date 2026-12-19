-- Telegram bot: one row per chat (settings) and its city subscriptions.
CREATE TABLE IF NOT EXISTS tg_chats (
    chat_id     INTEGER PRIMARY KEY,
    lang        TEXT NOT NULL DEFAULT 'ru',
    threshold   INTEGER NOT NULL DEFAULT 150,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tg_subscriptions (
    chat_id        INTEGER NOT NULL REFERENCES tg_chats(chat_id) ON DELETE CASCADE,
    city_id        INTEGER NOT NULL REFERENCES cities(id),
    -- 1 while the city is above the chat's threshold (an alert was sent, recovery not yet)
    alerting       INTEGER NOT NULL DEFAULT 0,
    last_alert_at  TEXT,
    created_at     TEXT NOT NULL,
    PRIMARY KEY (chat_id, city_id)
);
