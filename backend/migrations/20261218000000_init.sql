CREATE TABLE IF NOT EXISTS cities (
    id          INTEGER PRIMARY KEY,
    slug        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    name_en     TEXT NOT NULL,
    region      TEXT NOT NULL,
    lat         REAL NOT NULL,
    lon         REAL NOT NULL,
    population  INTEGER NOT NULL
);

-- One row per city per hour (UTC, "YYYY-MM-DDTHH:MM").
-- Past hours are kept forever, future hours are overwritten by fresher forecasts.
CREATE TABLE IF NOT EXISTS hourly (
    city_id      INTEGER NOT NULL REFERENCES cities(id),
    ts           TEXT NOT NULL,
    pm2_5        REAL,
    pm10         REAL,
    no2          REAL,
    so2          REAL,
    co           REAL,
    o3           REAL,
    us_aqi       REAL,
    temperature  REAL,
    wind_speed   REAL,
    PRIMARY KEY (city_id, ts)
);

CREATE TABLE IF NOT EXISTS collector_runs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at     TEXT NOT NULL,
    finished_at    TEXT NOT NULL,
    ok_cities      INTEGER NOT NULL,
    failed_cities  INTEGER NOT NULL,
    error          TEXT
);

INSERT OR IGNORE INTO cities (id, slug, name, name_en, region, lat, lon, population) VALUES
 (1,  'astana',        'Астана',          'Astana',        'Астана',                    51.1694, 71.4491, 1400000),
 (2,  'almaty',        'Алматы',          'Almaty',        'Алматы',                    43.2389, 76.8897, 2300000),
 (3,  'shymkent',      'Шымкент',         'Shymkent',      'Шымкент',                   42.3417, 69.5901, 1200000),
 (4,  'karaganda',     'Караганда',       'Karaganda',     'Карагандинская обл.',       49.8047, 73.1094,  500000),
 (5,  'temirtau',      'Темиртау',        'Temirtau',      'Карагандинская обл.',       50.0549, 72.9646,  180000),
 (6,  'petropavlovsk', 'Петропавловск',   'Petropavlovsk', 'Северо-Казахстанская обл.', 54.8753, 69.1628,  220000),
 (7,  'pavlodar',      'Павлодар',        'Pavlodar',      'Павлодарская обл.',         52.2873, 76.9674,  360000),
 (8,  'ekibastuz',     'Экибастуз',       'Ekibastuz',     'Павлодарская обл.',         51.7298, 75.3266,  150000),
 (9,  'oskemen',       'Усть-Каменогорск','Oskemen',       'ВКО',                       49.9483, 82.6279,  340000),
 (10, 'semey',         'Семей',           'Semey',         'Абайская обл.',             50.4111, 80.2275,  350000),
 (11, 'aktobe',        'Актобе',          'Aktobe',        'Актюбинская обл.',          50.2839, 57.1670,  580000),
 (12, 'atyrau',        'Атырау',          'Atyrau',        'Атырауская обл.',           47.1164, 51.8833,  380000),
 (13, 'aktau',         'Актау',           'Aktau',         'Мангистауская обл.',        43.6500, 51.1600,  270000),
 (14, 'oral',          'Уральск',         'Oral',          'ЗКО',                       51.2333, 51.3667,  330000),
 (15, 'kostanay',      'Костанай',        'Kostanay',      'Костанайская обл.',         53.2144, 63.6246,  260000),
 (16, 'kyzylorda',     'Кызылорда',       'Kyzylorda',     'Кызылординская обл.',       44.8528, 65.5092,  330000),
 (17, 'taraz',         'Тараз',           'Taraz',         'Жамбылская обл.',           42.9000, 71.3667,  430000),
 (18, 'zhezkazgan',    'Жезказган',       'Zhezkazgan',    'Улытауская обл.',           47.7833, 67.7667,   90000);
