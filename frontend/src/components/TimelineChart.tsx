"use client";

import { useRef, useState } from "react";

import { colorForAqi, dateTimeLabel, dayLabel, fmt, textColorForAqi, toLocal } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";
import type { Point } from "@/lib/types";

const W = 900;
const H = 260;
const PAD = { left: 38, right: 10, top: 12, bottom: 30 };
const THRESHOLDS = [50, 100, 150, 200, 300];

export function TimelineChart({ series, tz, lang }: { series: Point[]; tz: number; lang: Lang }) {
  const dict = t(lang);
  const svgRef = useRef<SVGSVGElement>(null);
  const [hover, setHover] = useState<number | null>(null);

  if (series.length === 0) return <p className="text-sm text-muted">{dict.chart.empty}</p>;

  const maxAqi = Math.max(...series.map((p) => Math.max(p.aqi ?? 0, p.aqiAdjusted ?? 0)));
  const yMax = Math.max(150, Math.ceil((maxAqi * 1.1) / 50) * 50);
  const innerW = W - PAD.left - PAD.right;
  const innerH = H - PAD.top - PAD.bottom;
  const step = innerW / series.length;
  const x = (i: number) => PAD.left + i * step;
  const y = (v: number) => PAD.top + innerH - (v / yMax) * innerH;
  const nowIndex = series.findIndex((p) => p.forecast);
  // Corrected forecast as a line over the CAMS bars, starting from the last observed hour.
  const adjustedPath = series
    .map((p, i) => ({ i, v: p.forecast ? p.aqiAdjusted : i === nowIndex - 1 ? p.aqi : undefined }))
    .filter((p): p is { i: number; v: number } => typeof p.v === "number")
    .map((p, k) => `${k ? "L" : "M"}${(x(p.i) + step / 2).toFixed(1)},${y(p.v).toFixed(1)}`)
    .join(" ");
  const hasAdjusted = series.some((p) => p.aqiAdjusted !== undefined);
  const midnights = series.map((p, i) => ({ i, d: toLocal(p.ts, tz) })).filter(({ d }) => d.getUTCHours() === 0);

  function onMove(e: React.MouseEvent<SVGSVGElement>) {
    const rect = svgRef.current!.getBoundingClientRect();
    const px = ((e.clientX - rect.left) / rect.width) * W;
    const i = Math.floor((px - PAD.left) / step);
    setHover(i >= 0 && i < series.length ? i : null);
  }

  const hp = hover !== null ? series[hover] : null;

  return (
    <div className="-mx-1 overflow-x-auto px-1">
      <div className="relative min-w-[640px]">
        <svg
          ref={svgRef}
          viewBox={`0 0 ${W} ${H}`}
          className="w-full select-none"
          onMouseMove={onMove}
          onMouseLeave={() => setHover(null)}
          role="img"
          aria-label={dict.city.timeline}
        >
          {THRESHOLDS.filter((t) => t < yMax).map((t) => (
            <g key={t}>
              <line x1={PAD.left} x2={W - PAD.right} y1={y(t)} y2={y(t)} stroke="#22304d" strokeDasharray="3 4" />
              <text x={PAD.left - 6} y={y(t) + 4} textAnchor="end" fontSize="10" fill="#8a9bbd">
                {t}
              </text>
            </g>
          ))}
          {midnights.map(({ i }) => (
            <g key={i}>
              <line x1={x(i)} x2={x(i)} y1={PAD.top} y2={H - PAD.bottom} stroke="#1b2742" />
              <text x={x(i) + 12 * step} y={H - 10} textAnchor="middle" fontSize="10" fill="#8a9bbd">
                {dayLabel(series[i].ts, tz, lang)}
              </text>
            </g>
          ))}
          {series.map((p, i) =>
            p.aqi === null ? null : (
              <rect
                key={p.ts}
                x={x(i) + 0.15}
                y={y(p.aqi)}
                width={Math.max(step - 0.3, 0.5)}
                height={Math.max(innerH - (y(p.aqi) - PAD.top), 1)}
                fill={colorForAqi(p.aqi)}
                opacity={p.forecast ? 0.38 : hover === i ? 1 : 0.85}
                rx={step > 4 ? 1 : 0}
              />
            ),
          )}
          {hasAdjusted && (
            <path d={adjustedPath} fill="none" stroke="#f8fafc" strokeWidth="2" strokeDasharray="4 3" opacity="0.9" />
          )}
          {nowIndex > 0 && (
            <g>
              <line
                x1={x(nowIndex)}
                x2={x(nowIndex)}
                y1={PAD.top - 4}
                y2={H - PAD.bottom}
                stroke="#5eead4"
                strokeWidth="1.5"
              />
              <text x={x(nowIndex) + 5} y={PAD.top + 6} fontSize="10" fill="#5eead4">
                {dict.chart.forecastArrow}
              </text>
            </g>
          )}
          {hover !== null && (
            <line
              x1={x(hover) + step / 2}
              x2={x(hover) + step / 2}
              y1={PAD.top}
              y2={H - PAD.bottom}
              stroke="#e2e8f0"
              strokeOpacity="0.4"
            />
          )}
        </svg>
        {hp && hover !== null && (
          <div
            className="pointer-events-none absolute top-2 rounded-lg border border-line bg-panel px-3 py-2 text-xs shadow-xl"
            style={{
              left: `${((x(hover) + step / 2) / W) * 100}%`,
              transform: hover > series.length * 0.7 ? "translateX(-105%)" : "translateX(8px)",
            }}
          >
            <div className="font-medium text-white">{dateTimeLabel(hp.ts, tz, lang)}</div>
            <div className="mt-0.5">
              AQI <b style={{ color: textColorForAqi(hp.aqi) }}>{fmt(hp.aqi)}</b> · PM2.5 {fmt(hp.pm25, 1, lang)}{" "}
              {dict.units.ugm3}
            </div>
            {hp.aqiAdjusted !== undefined && (
              <div className="text-slate-100">
                {dict.chart.adjustedValue}: AQI <b>{fmt(hp.aqiAdjusted)}</b>
              </div>
            )}
            {hp.forecast && <div className="text-accent">{dict.chart.forecast}</div>}
          </div>
        )}
      </div>
      {hasAdjusted && (
        <div className="mt-2 flex items-center gap-2 text-[11px] text-muted">
          <svg width="22" height="6" aria-hidden>
            <line x1="0" y1="3" x2="22" y2="3" stroke="#f8fafc" strokeWidth="2" strokeDasharray="4 3" />
          </svg>
          {dict.chart.adjustedLine}
        </div>
      )}
    </div>
  );
}
