-- Snapshots of what the forecast promised, to measure accuracy once the hour arrives.
CREATE TABLE IF NOT EXISTS forecast_issues (
    city_id     INTEGER NOT NULL REFERENCES cities(id),
    issued_at   TEXT NOT NULL,   -- hour when the forecast was fetched (UTC)
    target_ts   TEXT NOT NULL,   -- hour the forecast is for (UTC)
    lead_hours  INTEGER NOT NULL,
    pm2_5       REAL,
    us_aqi      REAL,
    PRIMARY KEY (city_id, issued_at, lead_hours)
);
CREATE INDEX IF NOT EXISTS forecast_issues_target ON forecast_issues (city_id, target_ts);
