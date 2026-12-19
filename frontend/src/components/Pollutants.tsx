import { fmt } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";
import type { Snapshot } from "@/lib/types";

// WHO 2021 air quality guidelines (24-hour, O3 — 8-hour peak), µg/m³.
const ITEMS: { key: "pm25" | "pm10" | "no2" | "so2" | "o3" | "co"; name: string; who: number }[] = [
  { key: "pm25", name: "PM2.5", who: 15 },
  { key: "pm10", name: "PM10", who: 45 },
  { key: "no2", name: "NO₂", who: 25 },
  { key: "so2", name: "SO₂", who: 40 },
  { key: "o3", name: "O₃", who: 100 },
  { key: "co", name: "CO", who: 4000 },
];

export function Pollutants({ current, lang }: { current: Snapshot; lang: Lang }) {
  const dict = t(lang);
  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
      {ITEMS.map((item) => {
        const value = current[item.key];
        const ratio = value === null ? 0 : value / item.who;
        const color = ratio <= 1 ? "#22c55e" : ratio <= 2 ? "#eab308" : ratio <= 4 ? "#f97316" : "#ef4444";
        return (
          <div key={item.key} className="rounded-xl border border-line bg-panel-2/60 p-3">
            <div className="flex items-baseline justify-between">
              <span className="font-semibold text-white">{item.name}</span>
              <span className="text-[11px] text-muted">{dict.pollutants[item.key]}</span>
            </div>
            <div className="mt-1 text-xl font-semibold tabular-nums text-white">
              {fmt(value, item.key === "co" ? 0 : 1, lang)}{" "}
              <span className="text-xs font-normal text-muted">{dict.units.ugm3}</span>
            </div>
            <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/10">
              <div
                className="h-full rounded-full"
                style={{ width: `${Math.min(ratio / 4, 1) * 100}%`, background: color }}
              />
            </div>
            <div className="mt-1 text-[11px] text-muted">
              {value === null ? dict.noData : dict.pollutants.ratio(fmt(ratio, 1, lang), fmt(item.who, 0, lang))}
            </div>
          </div>
        );
      })}
    </div>
  );
}
