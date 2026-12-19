# Taza Aua 🌬️

> **English:** Taza Aua (“clean air” in Kazakh) is an air-quality service for 18 cities of Kazakhstan. It shows the
> US AQI, PM2.5 and other pollutants, a 7-day history and a 4-day forecast, a day × hour “smog calendar”, a city
> ranking and comparison, and measures **how accurate the forecast actually was** — then learns a per-city correction
> from the forecast's own past errors, validated walk-forward (no peeking into the future) and shown only when it
> measurably helps. An AI advisor tells people — kids, people with asthma, runners, older adults — when it is safer to go
> outside; weekly summaries and smog alerts arrive via a **Telegram bot**. Documented with **OpenAPI 3.1**.
> Built with **Rust (axum + SQLite)**, **Next.js 16**, **Docker** and any OpenAI-compatible LLM (Gemini / Ollama),
> covered by unit, API and end-to-end (Playwright) tests in CI. The interface is available in **Russian, Kazakh and English**.

**Таза ауа** — «чистый воздух» по-казахски. Качество воздуха в 18 городах Казахстана: AQI, PM2.5 и другие
загрязнители, история, прогноз, ИИ-советы и оповещения о смоге в Telegram.

Зимой в Караганде, Темиртау, Астане и других городах с угольным отоплением стоит смог, а удобных данных мало.
Taza Aua собирает их в одном месте и объясняет простым языком.

![Страница города: AQI, прогноз с поправкой Taza Aua, ИИ-советник](docs/screenshots/city.png)

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/smog-calendar.png" alt="Календарь смога"><br><sub>Календарь смога: AQI день × час</sub></td>
    <td width="50%"><img src="docs/screenshots/forecast-accuracy.png" alt="Точность прогноза"><br><sub>Точность прогноза: CAMS против поправки Taza Aua</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/weekly.png" alt="Итоги недели"><br><sub>Итоги недели</sub></td>
    <td><img src="docs/screenshots/compare.png" alt="Сравнение городов"><br><sub>Сравнение двух городов</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/mobile-kk.png" alt="Мобильная версия на казахском" width="260"><br><sub>Телефон, казахский язык</sub></td>
  </tr>
</table>

<sub>Скриншоты сделаны на демо-данных из <code>tools/mock-open-meteo</code>, а не на реальных измерениях.</sub>

## Возможности

**Карта и данные**
- 🗺️ Карта городов с цветными маркерами AQI, поиск и сортировка, ИИ-сводка по стране на главной
- 📈 AQI за 7 дней + прогноз на 4 дня; загрязнители PM2.5, PM10, NO₂, SO₂, O₃, CO в сравнении с нормами ВОЗ 2021
- 🏆 Рейтинг городов за сутки / неделю / месяц и ⚖️ сравнение любых двух городов
- ⬇️ Выгрузка почасовых данных в CSV для Excel / pandas

**Аналитика**
- 🗓️ «Календарь смога» — тепловая карта AQI день × час за 30 дней
- 🕗 «Когда воздух хуже всего» — средний PM2.5 по часам суток (виден вечерний пик печного отопления)
- 🚶 Лучшее 2-часовое окно для прогулки в ближайшие сутки
- 🗓 Итоги недели: сравнение с прошлой неделей и ИИ-итог (на сайте и в Telegram по воскресеньям)
- 🎯 «Насколько точен прогноз» — ошибка прогнозов на 6/24/48/72 часа по сравнению с фактом

**ИИ и оповещения**
- ✨ ИИ-советник с профилями (ребёнок, астма, спорт, пожилой) и свободными вопросами.
  Любой OpenAI-совместимый API (Gemini, Ollama/Qwen). Без ИИ — честно подписанный режим «по правилам»
- 🔔 Telegram-бот: воздух по запросу и оповещения о смоге и об улучшении воздуха

**Удобство**
- 🌐 Три языка: русский, казахский и английский (включая ответы ИИ); 📱 вёрстка для телефона и установка как приложение (PWA)
- ⚠️ Предупреждение, если источник данных недоступен и показаны старые значения

## Как устроено

```
                 ┌──────────── каждый час ────────────┐
Open-Meteo ────► │ Rust collector (ретраи, дозагрузка │ ──► SQLite ──► axum API ──► Next.js ──► браузер
(модель CAMS)    │ пропусков, снимки прогнозов)       │                  │   ▲
                 └────────────────────────────────────┘                  │   └── Caddy (HTTPS) в проде
                                                                         ├──► LLM (Gemini / Ollama): советы, сводка
                                                                         └──► Telegram Bot API: команды, оповещения
```

| Часть | Технологии |
|---|---|
| Backend | Rust, axum, sqlx, SQLite, tokio — API, сборщик данных, Telegram-бот |
| Frontend | Next.js 16 (App Router, SSR), React 19, TypeScript, Tailwind 4, Leaflet |
| ИИ | OpenAI-compatible Chat API (Gemini / Ollama), лимиты на всех и на каждого посетителя |
| Данные | Open-Meteo Air Quality API (модель CAMS), без ключа |
| Инфраструктура | Docker Compose, Caddy (HTTPS), GitHub Actions |
| Тесты | cargo test (unit + API + бот), node:test, Playwright (e2e, десктоп и телефон) |

## Запуск

```bash
cp .env.example .env        # ключ ИИ и токен Telegram-бота — по желанию
docker compose up -d --build
```

Открыть http://localhost:3000. При первом старте backend скачивает историю за 3 месяца (≈10 секунд).

Локальная модель вместо Gemini: `docker compose --profile local-ai up -d --build`,
затем `docker compose exec ollama ollama pull qwen3:8b` и в `.env` указать `AI_BASE_URL=http://ollama:11434/v1`, `AI_MODEL=qwen3:8b`.

### На сервер (HTTPS)

`docker compose -f compose.prod.yml up -d --build` поднимает всё за Caddy с автоматическим сертификатом.
Пошаговая инструкция для Oracle Cloud: [deploy/README.md](deploy/README.md).

### Без Docker

```bash
cd backend && cargo run                     # http://localhost:8081/api
cd frontend && npm install && npm run dev   # http://localhost:3000
```

### Без интернета

`tools/mock-open-meteo/server.py` — детерминированная замена Open-Meteo, ИИ и Telegram Bot API
(только стандартная библиотека Python). `docker compose -f compose.yml -f compose.e2e.yml up` поднимает сайт на этих
данных — ключи и интернет не нужны.

## Telegram-бот (по желанию)

1. Создайте бота у [@BotFather](https://t.me/BotFather) командой `/newbot` и скопируйте токен.
2. Впишите его в `.env`: `TELEGRAM_BOT_TOKEN=...` (и `SITE_URL`, чтобы в сообщениях были ссылки на сайт).
3. Перезапустите: `docker compose up -d`. На странице каждого города появится кнопка «Подписаться в Telegram».

Бот работает через long polling, поэтому публичный адрес и вебхук не нужны — он запустится даже на домашнем компьютере.

| Команда | Что делает |
|---|---|
| `/now Караганда` или просто `Караганда` | воздух сейчас + лучшее время на улицу |
| `/subscribe Караганда` | оповещения: «смог!» при AQI ≥ порога и «стало чище», когда AQI упадёт на 25+ ниже порога |
| `/threshold 100` | свой порог (51–300, по умолчанию 150) |
| `/list`, `/unsubscribe …`, `/stop` | управление подписками (до 5 городов) |
| `/week Караганда` | итоги недели (подписчикам — каждое воскресенье в 20:00) |
| `/lang kk`, `/lang en` | қазақша, English (язык выбирается автоматически по настройкам Telegram) |

Повторное «смог!» по тому же городу — не чаще раза в 6 часов. Если подписаться во время смога, следующим придёт
сообщение об улучшении, а не дубль. Бот говорит на русском, казахском и английском. Если пользователь заблокировал бота, его подписки удаляются.

## API

Интерактивная документация: **`/api/backend/docs`** на сайте (Swagger UI), спецификация OpenAPI 3.1 — `/api/backend/openapi.json`.

| Метод | Путь | Что делает |
|---|---|---|
| GET | `/api/cities` | все города с текущим AQI |
| GET | `/api/cities/{slug}` | история, прогноз, календарь смога, статистика, лучшее окно |
| GET | `/api/ranking?period=24h\|7d\|30d` | рейтинг по PM2.5 |
| GET | `/api/accuracy?city=karaganda&days=30` | точность прогноза на 6/24/48/72 ч |
| GET | `/api/cities/{slug}/export.csv?days=30` | почасовые данные в CSV (до 92 дней) |
| POST | `/api/cities/{slug}/advice` | `{ "profile": "child", "question": "...", "lang": "en" }` → совет |
| GET | `/api/cities/{slug}/weekly?lang=kk` | итоги недели: цифры + ИИ-текст |
| GET | `/api/digest?lang=en` | ИИ-сводка по всем городам (кэш на час) |
| GET | `/api/status` | свежесть данных, последний сбор, ИИ, Telegram |

## Мониторинг

- Страница **`/status`** на сайте: общее состояние, свежесть данных, последний сбор, ИИ, Telegram, версия, аптайм.
- **`/api/metrics`** у backend в формате Prometheus (снаружи через сайт закрыт — читается внутри Docker-сети):
  `taza_aua_http_requests_total{route,method,status}`, `taza_aua_data_age_minutes`, `taza_aua_city_aqi{city}`,
  `taza_aua_collector_city_fetches_total`, `taza_aua_ai_requests_total{result}`, `taza_aua_telegram_messages_total` и др.

## Тесты

```bash
cd backend && cargo test       # 77 тестов: AQI, аналитика, «умный» прогноз (walk-forward), ИИ и лимиты, бот (3 языка), метрики, API, OpenAPI
cd frontend && npm test        # форматирование времени, цветов, переводов
```

**End-to-end** (Playwright, настоящий браузер, десктоп + телефон) — весь стек на фейковых данных:

```bash
docker compose -f compose.yml -f compose.e2e.yml up -d --build --wait
cd e2e && npm ci && npx playwright install chromium && npx playwright test
```

CI на каждый push: clippy + тесты backend → линтер, тесты и сборка frontend → сборка Docker-образов и 45 e2e-сценариев (включая доступность WCAG 2.1 AA на трёх языках и отсутствие нарушений CSP). Раз в неделю и на каждый push — аудит зависимостей (`cargo audit`, `npm audit`).

## Честно о данных

Это модельные оценки CAMS (Copernicus) для точки города, а не показания конкретной станции. Тренды и смог модель
показывает хорошо, но в отдельных районах может ошибаться. Точность прогноза считается по той же модели: прогноз
сравнивается с её более поздней оценкой того же часа. Советы — общие, не медицинские.

---
Версия 0.5.0-alpha · Мансур, North Kazakhstan University
