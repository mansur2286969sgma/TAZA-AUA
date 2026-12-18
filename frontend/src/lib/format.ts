// Timestamps from the backend are UTC "YYYY-MM-DDTHH:MM". All display is in Kazakhstan time (UTC+5 by default).

const MONTHS = ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];
const WEEKDAYS = ["вс", "пн", "вт", "ср", "чт", "пт", "сб"];

export function toLocal(ts: string, tzOffset = 5): Date {
  // Returned Date is shifted: read it ONLY with getUTC* methods.
  return new Date(Date.parse(`${ts}:00Z`) + tzOffset * 3_600_000);
}

const pad = (n: number) => String(n).padStart(2, "0");

export function timeLabel(ts: string, tzOffset = 5): string {
  const d = toLocal(ts, tzOffset);
  return `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;
}

export function dayLabel(ts: string, tzOffset = 5): string {
  const d = toLocal(ts, tzOffset);
  return `${WEEKDAYS[d.getUTCDay()]}, ${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`;
}

export function dateTimeLabel(ts: string, tzOffset = 5): string {
  return `${dayLabel(ts, tzOffset)}, ${timeLabel(ts, tzOffset)}`;
}

export function fmt(value: number | null | undefined, digits = 0): string {
  if (value === null || value === undefined || Number.isNaN(value)) return "—";
  return value.toLocaleString("ru-RU", { maximumFractionDigits: digits, minimumFractionDigits: 0 });
}

export function changeLabel(change: number | null): { text: string; tone: "up" | "down" | "flat" } {
  if (change === null) return { text: "нет данных за вчера", tone: "flat" };
  if (Math.abs(change) < 3) return { text: "как вчера", tone: "flat" };
  return change > 0
    ? { text: `+${change} к вчерашнему`, tone: "up" }
    : { text: `${change} к вчерашнему`, tone: "down" };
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

/** Text colour that stays readable on top of an AQI colour. */
export function inkForAqi(aqi: number | null | undefined): string {
  const c = colorForAqi(aqi);
  return c === "#eab308" || c === "#22c55e" ? "#0b1220" : "#ffffff";
}
