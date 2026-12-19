# Taza Aua 🌬️

> **English:** Taza Aua (“clean air” in Kazakh) is an air-quality map for 18 cities of Kazakhstan. It shows the US AQI,
> PM2.5 and other pollutants, a 7-day history, a 4-day forecast, a day × hour “smog calendar”, a city ranking and an
> AI advisor that tells people — kids, people with asthma, runners, older adults — when it is safer to go outside.
> Built with **Rust (axum + SQLite)**, **Next.js 16**, **Docker** and any OpenAI-compatible LLM (Gemini / Ollama).
> The interface is available in **Russian and English** (switch in the header).


**Таза ауа** — «чистый воздух» по-казахски. Карта качества воздуха в 18 городах Казахстана: AQI, PM2.5 и другие
загрязнители, история, прогноз на 4 дня и ИИ-советник, который подсказывает, когда безопаснее выходить на улицу.

Зимой в Караганде, Темиртау, Астане и других городах с угольным отоплением стоит смог, а удобных данных мало.
Taza Aua собирает их в одном месте и объясняет простым языком.

## Возможности

- 🗺️ Карта городов с цветными маркерами AQI, поиск и сортировка
- 📈 График AQI за 7 дней + прогноз на 4 дня (с подсказками по наведению)
- 🧪 Загрязнители PM2.5, PM10, NO₂, SO₂, O₃, CO в сравнении с нормами ВОЗ 2021
- 🗓️ «Календарь смога» — тепловая карта AQI день × час за 30 дней
- 🕗 «Когда воздух хуже всего» — средний PM2.5 по часам суток за 30 дней
- 🎯 «Насколько точен прогноз»: ошибка прогноза на 6/24/48/72 часа по сравнению с фактом
- 🚶 Лучшее 2-часовое окно для прогулки в ближайшие сутки
- ⚖️ Сравнение двух городов: общий график PM2.5, таблица показателей
- 🏆 Рейтинг городов за сутки / неделю / месяц
- ⬇️ Выгрузка почасовых данных в CSV для анализа в Excel / pandas
- 📱 Адаптивная вёрстка для телефона
- 🌐 Русский и английский интерфейс (переключатель RU/EN), ИИ отвечает на выбранном языке
- 📰 ИИ-сводка по стране на главной: где хуже и лучше всего прямо сейчас
- 🔔 Telegram-бот: воздух в городе по запросу и оповещения о смоге (с гистерезисом и защитой от спама)
- ✨ ИИ-советник с профилями (ребёнок, астма, спорт, пожилой) и свободными вопросами.
  Работает с любым OpenAI-совместимым API (Gemini, Ollama/Qwen). Без ИИ — честный режим «по правилам»

## Стек

| Часть | Технологии |
|---|---|
| Backend | Rust, axum, sqlx, SQLite, tokio (фоновый сборщик данных раз в час) |
| Frontend | Next.js 16, React 19, TypeScript, Tailwind 4, Leaflet |
| ИИ | OpenAI-compatible Chat API (Gemini / Ollama) |
| Данные | Open-Meteo Air Quality API (модель CAMS), без ключа |
| Инфраструктура | Docker Compose, GitHub Actions |

```
Open-Meteo ──► Rust collector ──► SQLite ──► axum API ──► Next.js (SSR + proxy) ──► браузер
                                              │
                                              └──► LLM (Gemini / Ollama) — ИИ-советник
```

## Запуск

```bash
cp .env.example .env        # ключ ИИ — по желанию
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
cd backend && cargo run                 # http://localhost:8081/api
cd frontend && npm install && npm run dev   # http://localhost:3000
```

## Telegram-бот (по желанию)

1. Создайте бота у [@BotFather](https://t.me/BotFather) командой `/newbot` и скопируйте токен.
2. Впишите его в `.env`: `TELEGRAM_BOT_TOKEN=...` (и `SITE_URL`, чтобы в сообщениях были ссылки на сайт).
3. Перезапустите: `docker compose up -d`. На странице каждого города появится кнопка «Подписаться в Telegram».

Бот работает через long polling, поэтому публичный адрес и вебхук не нужны, он запустится даже на домашнем компьютере.

| Команда | Что делает |
|---|---|
| `/now Караганда` или просто `Караганда` | воздух сейчас + лучшее время на улицу |
| `/subscribe Караганда` | оповещения: «смог!» при AQI ≥ порога и «стало чище», когда AQI упадёт на 25+ ниже порога |
| `/threshold 100` | свой порог (51–300, по умолчанию 150) |
| `/list`, `/unsubscribe …`, `/stop` | управление подписками (до 5 городов) |
| `/lang en` | English |

Повторное «смог!» по тому же городу — не чаще раза в 6 часов. Если пользователь заблокировал бота, его подписки удаляются.

## API

| Метод | Путь | Что делает |
|---|---|---|
| GET | `/api/cities` | все города с текущим AQI |
| GET | `/api/cities/{slug}` | история, прогноз, статистика, лучшее окно |
| GET | `/api/ranking?period=24h\|7d\|30d` | рейтинг по PM2.5 |
| POST | `/api/cities/{slug}/advice` | `{ "profile": "child", "question": "..." }` → совет |
| GET | `/api/cities/{slug}/export.csv?days=30` | почасовые данные в CSV (до 92 дней) |
| GET | `/api/accuracy?city=karaganda&days=30` | точность прогноза по горизонтам |
| GET | `/api/digest` | ИИ-сводка по всем городам (кэш на час) |
| GET | `/api/status` | состояние сборщика и ИИ |

## Тесты

```bash
cd backend && cargo test       # unit + API-тесты (AQI, парсинг, ретраи, аналитика, ИИ-фолбэк)
cd frontend && npm test        # форматирование времени, цветов, переводов
```

**End-to-end** (Playwright, настоящий браузер, десктоп + телефон) — весь стек на фейковых данных:

```bash
docker compose -f compose.yml -f compose.e2e.yml up -d --build --wait
cd e2e && npm ci && npx playwright install chromium && npx playwright test
```

CI на каждый push: clippy + тесты backend, линтер + тесты + сборка frontend, сборка Docker-образов и e2e-тесты.

## Разработка без интернета

`tools/mock-open-meteo/server.py` — детерминированная замена Open-Meteo и ИИ (только стандартная библиотека Python).
`docker compose -f compose.yml -f compose.e2e.yml up` поднимает сайт на этих данных, ключи и интернет не нужны.

## Честно о данных

Это модельные оценки CAMS (Copernicus) для точки города, а не показания конкретной станции. Тренды и смог модель
показывает хорошо, но в отдельных районах может ошибаться. Советы — общие, не медицинские.

---
Версия 0.2.0-alpha · Мансур, North Kazakhstan University
