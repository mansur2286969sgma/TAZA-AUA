-- When data for a city was last fetched successfully: after downtime the collector
-- asks for exactly as much history as it missed.
ALTER TABLE cities ADD COLUMN last_collected_at TEXT;

-- Cross-city time filters (ranking, freshness) scan by ts.
CREATE INDEX IF NOT EXISTS hourly_ts ON hourly (ts);
