"use client";

import { useRef, useState } from "react";

import { dateTimeLabel, dayLabel, fmt, toLocal } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";
import type { Point } from "@/lib/types";

const W = 900;
const H = 280;
const PAD = { left: 40, right: 12, top: 16, bottom: 30 };
export const COLORS = ["#5eead4", "#f472b6"];

interface Series {
  name: string;
  points: Point[];
}

/** Two PM2.5 lines on one time axis; the forecast part is dashed. */
export function CompareChart({ a, b, tz, lang }: { a: Series; b: Series; tz: number; lang: Lang }) {
  const dict = t(lang);
  const svgRef = useRef<SVGSVGElement>(null);
  const [hover, setHover] = useState<number | null>(null);

  const times = Array.from(new Set([...a.points, ...b.points].map((p) => p.ts))).sort();
  if (times.length < 2) return <p className="text-sm text-muted">{dict.chart.empty}</p>;
  const index = new Map(times.map((ts, i) => [ts, i]));
  const byTs = (s: Series) => new Map(s.points.map((p) => [p.ts, p]));
  const maps = [byTs(a), byTs(b)];

  const max = Math.max(30, ...[...a.points, ...b.points].map((p) => p.pm25 ?? 0)) * 1.1;
  const innerW = W - PAD.left - PAD.right;
  const innerH = H - PAD.top - PAD.bottom;
  const x = (i: number) => PAD.left + (i / (times.length - 1)) * innerW;
  const y = (v: number) => PAD.top + innerH - (v / max) * innerH;
  const nowIdx = a.points.findIndex((p) => p.forecast);
  const nowX = nowIdx > 0 ? x(index.get(a.points[nowIdx].ts) ?? 0) : null;
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(max * f));

  function path(s: Series, forecast: boolean) {
    const observed = s.points.filter((p) => !p.forecast && p.pm25 !== null);
    const pts = forecast ? [...observed.slice(-1), ...s.points.filter((p) => p.forecast && p.pm25 !== null)] : observed;
    return pts.map((p, k) => `${k ? "L" : "M"}${x(index.get(p.ts)!).toFixed(1)},${y(p.pm25!).toFixed(1)}`).join(" ");
  }

  function onMove(e: React.MouseEvent<SVGSVGElement>) {
    const rect = svgRef.current!.getBoundingClientRect();
    const px = ((e.clientX - rect.left) / rect.width) * W;
    const i = Math.round(((px - PAD.left) / innerW) * (times.length - 1));
    setHover(i >= 0 && i < times.length ? i : null);
  }

  const midnights = times.map((ts, i) => ({ ts, i })).filter(({ ts }) => toLocal(ts, tz).getUTCHours() === 0);
  const hts = hover !== null ? times[hover] : null;

  return (
    <div className="overflow-x-auto">
      <div className="relative min-w-[640px]">
        <svg
          ref={svgRef}
          viewBox={`0 0 ${W} ${H}`}
          className="w-full select-none"
          onMouseMove={onMove}
          onMouseLeave={() => setHover(null)}
          role="img"
          aria-label={dict.compare.subtitle}
        >
          {ticks.map((v) => (
            <g key={v}>
              <line x1={PAD.left} x2={W - PAD.right} y1={y(v)} y2={y(v)} stroke="#22304d" strokeDasharray="3 4" />
              <text x={PAD.left - 6} y={y(v) + 4} textAnchor="end" fontSize="10" fill="#8a9bbd">
                {v}
              </text>
            </g>
          ))}
          <line x1={PAD.left} x2={W - PAD.right} y1={y(15)} y2={y(15)} stroke="#22c55e" strokeOpacity="0.5" />
          {midnights.map(({ ts, i }) => (
            <text key={ts} x={x(i) + 30} y={H - 10} textAnchor="middle" fontSize="10" fill="#8a9bbd">
              {dayLabel(ts, tz, lang)}
            </text>
          ))}
          {nowX !== null && (
            <g>
              <line x1={nowX} x2={nowX} y1={PAD.top - 4} y2={H - PAD.bottom} stroke="#e2e8f0" strokeOpacity="0.35" />
              <text x={nowX + 5} y={PAD.top + 6} fontSize="10" fill="#e2e8f0" fillOpacity="0.7">
                {dict.chart.forecastArrow}
              </text>
            </g>
          )}
          {[a, b].map((s, k) => (
            <g key={s.name}>
              <path d={path(s, false)} fill="none" stroke={COLORS[k]} strokeWidth="2" strokeLinejoin="round" />
              <path
                d={path(s, true)}
                fill="none"
                stroke={COLORS[k]}
                strokeWidth="2"
                strokeDasharray="5 4"
                opacity="0.7"
              />
            </g>
          ))}
          {hover !== null && (
            <line x1={x(hover)} x2={x(hover)} y1={PAD.top} y2={H - PAD.bottom} stroke="#e2e8f0" strokeOpacity="0.4" />
          )}
        </svg>
        {hts && hover !== null && (
          <div
            className="pointer-events-none absolute top-2 rounded-lg border border-line bg-panel px-3 py-2 text-xs shadow-xl"
            style={{
              left: `${(x(hover) / W) * 100}%`,
              transform: hover > times.length * 0.7 ? "translateX(-105%)" : "translateX(8px)",
            }}
          >
            <div className="font-medium text-white">{dateTimeLabel(hts, tz, lang)}</div>
            {[a, b].map((s, k) => (
              <div key={s.name} style={{ color: COLORS[k] }}>
                {s.name}: PM2.5 {fmt(maps[k].get(hts)?.pm25, 1, lang)} {dict.units.ugm3}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
