import assert from "node:assert/strict";
import { test } from "node:test";

import { changeLabel, colorForAqi, dayLabel, fmt, timeLabel } from "../src/lib/format.ts";

test("UTC timestamps are shown in Kazakhstan time", () => {
  assert.equal(timeLabel("2026-12-18T16:00"), "21:00");
  assert.equal(timeLabel("2026-12-18T20:00"), "01:00");
  assert.equal(dayLabel("2026-12-18T20:00"), "сб, 19 дек");
});

test("AQI colours follow the US scale boundaries", () => {
  assert.equal(colorForAqi(50), "#22c55e");
  assert.equal(colorForAqi(51), "#eab308");
  assert.equal(colorForAqi(301), "#7f1d1d");
  assert.equal(colorForAqi(null), "#475569");
});

test("change label is calm for small changes", () => {
  assert.equal(changeLabel(2).tone, "flat");
  assert.equal(changeLabel(15).text, "+15 к вчерашнему");
  assert.equal(changeLabel(-9).tone, "down");
});

test("fmt handles empty values", () => {
  assert.equal(fmt(null), "—");
  assert.equal(fmt(12.345, 1), "12,3");
});

test("English labels", async () => {
  const { dayLabel, changeLabel, shortDate } = await import("../src/lib/format.ts");
  assert.equal(dayLabel("2026-12-18T20:00", 5, "en"), "Sat, Dec 19");
  assert.equal(changeLabel(15, "en").text, "+15 vs yesterday");
  assert.equal(shortDate("2026-12-01", "en"), "Dec 1");
  assert.equal(shortDate("2026-12-01"), "1 дек");
});

test("age in minutes from an hourly UTC timestamp", async () => {
  const { ageMinutes } = await import("../src/lib/format.ts");
  const now = Date.parse("2026-12-19T12:30:00Z");
  assert.equal(ageMinutes("2026-12-19T12:00", now), 30);
  assert.equal(ageMinutes("2026-12-19T08:00", now), 270);
});

test("AQI colours meet WCAG AA contrast (4.5:1) for badge digits and coloured text", async () => {
  const { LEVELS, inkForAqi, textColorForAqi } = await import("../src/lib/format.ts");
  const lum = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
    const f = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
  };
  const contrast = (a: string, b: string) => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  for (const level of LEVELS) {
    const aqi = level.from + 1;
    assert.ok(contrast(inkForAqi(aqi), level.color) >= 4.5, `badge ${level.key}`);
    for (const panel of ["#111a2e", "#16213a", "#0b1220"]) {
      assert.ok(contrast(textColorForAqi(aqi), panel) >= 4.5, `text ${level.key} on ${panel}`);
    }
  }
});
