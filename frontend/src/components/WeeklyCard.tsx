"use client";

import { useEffect, useState } from "react";

import { fmt, shortDate, textColorForAqi } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";
import type { WeeklyReport } from "@/lib/types";

export function WeeklyCard({ slug, lang }: { slug: string; lang: Lang }) {
  const dict = t(lang);
  const w = dict.weekly;
  const [data, setData] = useState<WeeklyReport | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    fetch(`/api/backend/cities/${slug}/weekly?lang=${lang}`)
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((d: WeeklyReport) => !cancelled && setData(d))
      .catch(() => !cancelled && setFailed(true));
    return () => {
      cancelled = true;
    };
  }, [slug, lang]);

  if (failed) return null;
  const week = data?.report.thisWeek;
  const pct = data?.report.pm25ChangePct ?? null;

  return (
    <section className="card p-5">
      <div className="flex items-baseline justify-between gap-3">
        <h2 className="text-lg font-semibold text-white">🗓 {w.title}</h2>
        {week && (
          <span className="text-xs text-muted">
            {shortDate(week.from, lang)} – {shortDate(week.to, lang)}
          </span>
        )}
      </div>

      {!data ? (
        <div className="mt-3 space-y-2">
          {[85, 70, 60].map((x) => (
            <div key={x} className="h-3 animate-pulse rounded bg-white/10" style={{ width: `${x}%` }} />
          ))}
        </div>
      ) : week?.avgAqi == null ? (
        <p className="mt-3 text-sm text-muted">{w.noData}</p>
      ) : (
        <>
          <div className="mt-3 grid grid-cols-3 gap-3">
            <div className="rounded-xl bg-white/5 p-3">
              <div className="text-[11px] text-muted">{w.avgAqi}</div>
              <div className="text-xl font-semibold tabular-nums" style={{ color: textColorForAqi(week.avgAqi) }}>
                {fmt(week.avgAqi, 0, lang)}
              </div>
              <div
                className={`text-[11px] ${pct === null || Math.abs(pct) < 5 ? "text-muted" : pct < 0 ? "text-emerald-400" : "text-rose-400"}`}
              >
                {pct === null ? "—" : Math.abs(pct) < 5 ? w.same : `${w.change(pct)}`}
              </div>
            </div>
            <div className="rounded-xl bg-white/5 p-3">
              <div className="text-[11px] text-muted">{w.whoDays}</div>
              <div className="text-xl font-semibold tabular-nums text-white">
                {week.daysAboveWho}
                <span className="text-sm font-normal text-muted"> / {week.daysWithData}</span>
              </div>
            </div>
            <div className="rounded-xl bg-white/5 p-3">
              <div className="text-[11px] text-muted">{w.smogHours}</div>
              <div className="text-xl font-semibold tabular-nums text-white">{week.smogHours}</div>
            </div>
          </div>

          {week.worstDay && week.bestDay && (
            <div className="mt-3 flex flex-wrap gap-x-6 gap-y-1 text-sm">
              <span className="text-muted">
                {w.worst}: <b className="text-white">{shortDate(week.worstDay.date, lang)}</b>{" "}
                <span style={{ color: textColorForAqi(week.worstDay.avgAqi) }}>AQI {week.worstDay.avgAqi}</span>
              </span>
              <span className="text-muted">
                {w.best}: <b className="text-white">{shortDate(week.bestDay.date, lang)}</b>{" "}
                <span style={{ color: textColorForAqi(week.bestDay.avgAqi) }}>AQI {week.bestDay.avgAqi}</span>
              </span>
            </div>
          )}

          <div className="mt-3 rounded-xl border border-line bg-panel-2/70 p-3">
            <div className="mb-1 flex justify-end">
              <span
                className={`rounded-full px-2 py-0.5 text-[10px] ${data.summary.source === "ai" ? "bg-accent/15 text-accent" : "bg-white/5 text-muted"}`}
              >
                {data.summary.source === "ai" ? `${dict.ai.badge} · ${data.summary.model}` : dict.ai.rules}
              </span>
            </div>
            <div className="whitespace-pre-line text-sm leading-relaxed text-slate-200">{data.summary.text}</div>
          </div>
        </>
      )}
    </section>
  );
}
