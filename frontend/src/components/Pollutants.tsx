import { fmt } from "@/lib/format";
import type { Snapshot } from "@/lib/types";

// WHO 2021 air quality guidelines (24-hour, O3 — 8-hour peak), µg/m³.
const ITEMS: { key: keyof Snapshot; name: string; hint: string; who: number }[] = [
  { key: "pm25", name: "PM2.5", hint: "мелкая пыль, сажа", who: 15 },
  { key: "pm10", name: "PM10", hint: "крупная пыль", who: 45 },
  { key: "no2", name: "NO₂", hint: "выхлопы, ТЭЦ", who: 25 },
  { key: "so2", name: "SO₂", hint: "сжигание угля", who: 40 },
  { key: "o3", name: "O₃", hint: "озон", who: 100 },
  { key: "co", name: "CO", hint: "угарный газ", who: 4000 },
];

export function Pollutants({ current }: { current: Snapshot }) {
  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
      {ITEMS.map((item) => {
        const value = current[item.key] as number | null;
        const ratio = value === null ? 0 : value / item.who;
        const color = ratio <= 1 ? "#22c55e" : ratio <= 2 ? "#eab308" : ratio <= 4 ? "#f97316" : "#ef4444";
        return (
          <div key={item.key} className="rounded-xl border border-line bg-panel-2/60 p-3">
            <div className="flex items-baseline justify-between">
              <span className="font-semibold text-white">{item.name}</span>
              <span className="text-[11px] text-muted">{item.hint}</span>
            </div>
            <div className="mt-1 text-xl font-semibold tabular-nums text-white">
              {fmt(value, item.key === "co" ? 0 : 1)} <span className="text-xs font-normal text-muted">мкг/м³</span>
            </div>
            <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/10">
              <div
                className="h-full rounded-full"
                style={{ width: `${Math.min(ratio / 4, 1) * 100}%`, background: color }}
              />
            </div>
            <div className="mt-1 text-[11px] text-muted">
              {value === null ? "нет данных" : `${fmt(ratio, 1)}× от ориентира ВОЗ (${fmt(item.who)})`}
            </div>
          </div>
        );
      })}
    </div>
  );
}
