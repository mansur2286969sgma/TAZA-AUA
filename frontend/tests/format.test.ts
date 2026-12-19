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
