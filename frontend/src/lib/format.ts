// Timestamps from the backend are UTC "YYYY-MM-DDTHH:MM". All display is in Kazakhstan time (UTC+5 by default).

import { t, type Lang } from "./i18n.ts";

export function toLocal(ts: string, tzOffset = 5): Date {
  // Returned Date is shifted: read it ONLY with getUTC* methods.
  return new Date(Date.parse(`${ts}:00Z`) + tzOffset * 3_600_000);
}

const pad = (n: number) => String(n).padStart(2, "0");

export function timeLabel(ts: string, tzOffset = 5): string {
  const d = toLocal(ts, tzOffset);
  return `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;
}

export function dayLabel(ts: string, tzOffset = 5, lang: Lang = "ru"): string {
  const d = toLocal(ts, tzOffset);
  const dict = t(lang);
  return lang === "en"
    ? `${dict.weekdays[d.getUTCDay()]}, ${dict.months[d.getUTCMonth()]} ${d.getUTCDate()}`
    : `${dict.weekdays[d.getUTCDay()]}, ${d.getUTCDate()} ${dict.months[d.getUTCMonth()]}`;
}

export function dateTimeLabel(ts: string, tzOffset = 5, lang: Lang = "ru"): string {
  return `${dayLabel(ts, tzOffset, lang)}, ${timeLabel(ts, tzOffset)}`;
}

/** "YYYY-MM-DD" → "19 дек" / "Dec 19". */
export function shortDate(date: string, lang: Lang = "ru"): string {
  const [, m, d] = date.split("-").map(Number);
  const months = t(lang).months;
  return lang === "en" ? `${months[m - 1]} ${d}` : `${d} ${months[m - 1]}`;
}

/** Minutes since an hourly UTC timestamp. */
export function ageMinutes(ts: string, now: number = Date.now()): number {
  return Math.round((now - Date.parse(`${ts}:00Z`)) / 60_000);
}

export const STALE_AFTER_MIN = 180;

export function fmt(value: number | null | undefined, digits = 0, lang: Lang = "ru"): string {
  if (value === null || value === undefined || Number.isNaN(value)) return "—";
  return value.toLocaleString(lang === "en" ? "en-US" : "ru-RU", {
    maximumFractionDigits: digits,
    minimumFractionDigits: 0,
  });
}

export function changeLabel(change: number | null, lang: Lang = "ru"): { text: string; tone: "up" | "down" | "flat" } {
  const c = t(lang).change;
  if (change === null) return { text: c.none, tone: "flat" };
  if (Math.abs(change) < 3) return { text: c.same, tone: "flat" };
  return change > 0 ? { text: c.up(change), tone: "up" } : { text: c.down(change), tone: "down" };
}

/** US AQI scale for legends and charts. */
export const LEVELS = [
  { key: "good", label: "Хорошо", color: "#22c55e", from: 0, to: 50 },
  { key: "moderate", label: "Умеренно", color: "#eab308", from: 51, to: 100 },
  { key: "sensitive", label: "Вредно для чувствительных", color: "#f97316", from: 101, to: 150 },
  { key: "unhealthy", label: "Вредно", color: "#ef4444", from: 151, to: 200 },
  { key: "very_unhealthy", label: "Очень вредно", color: "#a855f7", from: 201, to: 300 },
  { key: "hazardous", label: "Опасно", color: "#7f1d1d", from: 301, to: 500 },
] as const;

export function colorForAqi(aqi: number | null | undefined): string {
  if (aqi === null || aqi === undefined) return "#475569";
  const rounded = Math.round(aqi);
  return (LEVELS.find((l) => rounded <= l.to) ?? LEVELS[LEVELS.length - 1]).color;
}

/** Text colour on top of an AQI colour (badges, map pins): ≥ 4.5:1 contrast on every level (WCAG AA). */
export function inkForAqi(aqi: number | null | undefined): string {
  return colorForAqi(aqi) === "#7f1d1d" ? "#ffffff" : "#0b1220";
}

// The darker level colours are too dim as *text* on the dark cards; lighter shades of the same hue keep ≥ 4.5:1.
const TEXT_SHADES: Record<string, string> = {
  "#ef4444": "#f87171",
  "#a855f7": "#c084fc",
  "#7f1d1d": "#fb7185",
};

/** AQI colour to use for text on dark backgrounds. */
export function textColorForAqi(aqi: number | null | undefined): string {
  const c = colorForAqi(aqi);
  return TEXT_SHADES[c] ?? c;
}

/** Same for a category colour coming from the API. */
export function textColorFor(color: string | undefined): string | undefined {
  return color ? (TEXT_SHADES[color] ?? color) : color;
}
