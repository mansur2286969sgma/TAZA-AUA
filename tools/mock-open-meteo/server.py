"""Deterministic stand-in for Open-Meteo (air quality + weather) and an OpenAI-compatible chat API.

Used by the end-to-end tests and for offline development. Standard library only.

    python server.py            # listens on 0.0.0.0:8090 (PORT env to change)

Backend settings:
    AIR_API_URL=http://localhost:8090/v1/air-quality
    WEATHER_API_URL=http://localhost:8090/v1/forecast
    AI_BASE_URL=http://localhost:8090/v1  AI_MODEL=mock-model   (optional)
    TELEGRAM_API_URL=http://localhost:8090  TELEGRAM_BOT_TOKEN=test (optional, fake Bot API)
"""

import json
import math
import os
import time
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

# EPA 2024 PM2.5 breakpoints → US AQI
BREAKPOINTS = [
    (0.0, 9.0, 0, 50),
    (9.1, 35.4, 51, 100),
    (35.5, 55.4, 101, 150),
    (55.5, 125.4, 151, 200),
    (125.5, 225.4, 201, 300),
    (225.5, 325.4, 301, 500),
]


def us_aqi(pm: float) -> int:
    c = math.floor(pm * 10) / 10
    for lo, hi, ilo, ihi in BREAKPOINTS:
        if c <= hi:
            return round((ihi - ilo) / (hi - lo) * (max(c, lo) - lo) + ilo)
    return 500


def base_level(lat: float, lon: float) -> float:
    """Coal-heated industrial north-east is dirtier, the south-west cleaner — roughly like reality."""
    industrial = 45 if abs(lat - 50) < 0.6 and abs(lon - 73) < 0.6 else 0  # Karaganda / Temirtau
    north = max(0.0, lat - 47) * 4
    wobble = (math.sin(lat * 12.9898 + lon * 78.233) * 43758.5453) % 1 * 8
    return 6 + industrial + north + wobble


def pm25(lat: float, lon: float, t: datetime) -> float:
    local_hour = (t.hour + 5) % 24
    evening = math.exp(-(((local_hour - 20) % 24) ** 2) / 8)  # stoves in the evening
    morning = 0.4 * math.exp(-(((local_hour - 8) % 24) ** 2) / 4)  # traffic
    midday = 0.35 * math.exp(-((local_hour - 14) ** 2) / 6)  # mixing, cleaner
    hours = t.timestamp() / 3600
    weather = 1 + 0.5 * math.sin(hours / 37 + lat)  # multi-day episodes
    noise = 0.1 * math.sin(hours * 1.7 + lon)
    return round(max(1.0, base_level(lat, lon) * (1 + 0.9 * evening + morning - midday) * weather * (1 + noise)), 1)


def hours_range(past_days: int, forecast_days: int):
    start = datetime.now(timezone.utc).replace(hour=0, minute=0, second=0, microsecond=0) - timedelta(days=past_days)
    return [start + timedelta(hours=i) for i in range((past_days + forecast_days) * 24)]


def forecast_error(lat: float, t: datetime, now: datetime) -> float:
    """Forecasts drift from what later "happens": the further ahead, the bigger the error."""
    lead = (t - now).total_seconds() / 3600
    if lead <= 0:
        return 1.0
    lead = min(lead, 96)
    # Like CAMS in coal-heated cities in winter: the further ahead, the more it underestimates smog.
    underestimate = 1 - 0.003 * lead
    return underestimate * (1 + lead * 0.006 * math.sin(t.timestamp() / 3600 * 0.37 + lat))


def air(q):
    lat, lon = float(q["latitude"]), float(q["longitude"])
    times = hours_range(int(q.get("past_days", 0)), int(q.get("forecast_days", 1)))
    now = datetime.now(timezone.utc)
    pm = [round(pm25(lat, lon, t) * forecast_error(lat, t, now), 1) for t in times]
    hourly = {
        "time": [t.strftime("%Y-%m-%dT%H:%M") for t in times],
        "pm2_5": pm,
        "pm10": [round(p * 1.4, 1) for p in pm],
        "carbon_monoxide": [round(200 + p * 8) for p in pm],
        "nitrogen_dioxide": [round(5 + p * 0.4, 1) for p in pm],
        "sulphur_dioxide": [round(3 + p * 0.6, 1) for p in pm],
        "ozone": [round(max(5, 60 - p * 0.5), 1) for p in pm],
        "us_aqi": [us_aqi(p) for p in pm],
    }
    for key in hourly:  # the real API has no data at the far end of the forecast
        if key != "time":
            hourly[key][-3:] = [None] * 3
    return {"latitude": lat, "longitude": lon, "timezone": "GMT", "hourly": hourly}


def weather(q):
    lat, lon = float(q["latitude"]), float(q["longitude"])
    times = hours_range(int(q.get("past_days", 0)), int(q.get("forecast_days", 1)))
    return {
        "latitude": lat,
        "longitude": lon,
        "timezone": "GMT",
        "hourly": {
            "time": [t.strftime("%Y-%m-%dT%H:%M") for t in times],
            "temperature_2m": [round(-12 + 6 * math.sin((t.hour - 4) / 24 * 2 * math.pi) - (lat - 45), 1) for t in times],
            "wind_speed_10m": [round(4 + 6 * abs(math.sin(t.timestamp() / 3600 / 30 + lon)), 1) for t in times],
        },
    }


def chat(body):
    user = next((m["content"] for m in body.get("messages", []) if m.get("role") == "user"), "")
    english = "LANGUAGE: English" in user
    kazakh = "LANGUAGE: қазақ" in user
    question = user.split("QUESTION:", 1)[1].strip() if "QUESTION:" in user else ""
    if kazakh:
        text = "• e2e сынақтарына арналған ЖИ жауабы.\n• Сұрақ: " + (question or "шолу")
    elif english:
        text = "• Mock AI advice for end-to-end tests.\n• Question: " + (question or "summary")
    else:
        text = "• Тестовый ответ ИИ для e2e-тестов.\n• Вопрос: " + (question or "сводка")
    return {"choices": [{"message": {"role": "assistant", "content": "<think>mock</think>" + text}}]}


SENT_MESSAGES = []


def telegram(method, body):
    """Fake Telegram Bot API: no incoming messages, outgoing ones are recorded."""
    if method == "getMe":
        return {"ok": True, "result": {"id": 1, "is_bot": True, "username": "TazaAuaTestBot"}}
    if method == "getUpdates":
        time.sleep(min(float(body.get("timeout", 0)), 2))  # cheap long polling
        return {"ok": True, "result": []}
    if method == "sendMessage":
        SENT_MESSAGES.append(body)
        return {"ok": True, "result": {"message_id": len(SENT_MESSAGES)}}
    return {"ok": False, "error_code": 404, "description": "Not Found"}


class Handler(BaseHTTPRequestHandler):
    def _send(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        url = urlparse(self.path)
        q = {k: v[0] for k, v in parse_qs(url.query).items()}
        if url.path == "/health":
            return self._send(200, {"ok": True})
        try:
            if url.path.endswith("/air-quality"):
                return self._send(200, air(q))
            if url.path.endswith("/forecast"):
                return self._send(200, weather(q))
        except (KeyError, ValueError) as e:
            return self._send(400, {"error": True, "reason": str(e)})
        self._send(404, {"error": True, "reason": "unknown path"})

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        if self.path.endswith("/chat/completions"):
            return self._send(200, chat(body))
        if self.path.startswith("/bot"):
            return self._send(200, telegram(self.path.rsplit("/", 1)[-1], body))
        self._send(404, {"error": "unknown path"})

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8090"))
    print(f"mock open-meteo on :{port}", flush=True)
    ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()
