import { fmt } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";
import type { Accuracy } from "@/lib/types";

import { RichText } from "./RichText";

const MIN_SAMPLES = 6;

export function ForecastAccuracy({ data, lang }: { data: Accuracy; lang: Lang }) {
  const a = t(lang).accuracy;
  const rows = data.leads.filter((l) => l.samples >= MIN_SAMPLES);
  const day = data.leads.find((l) => l.leadHours === 24 && l.samples >= MIN_SAMPLES);
  const pct = (v: number | null) => (v === null ? "—" : `${Math.round(v * 100)}%`);
  const adjustedFor = (lead: number) => data.adjusted?.find((l) => l.leadHours === lead);
  const gain = data.improvement === null ? null : Math.round(-data.improvement * 100);

  return (
    <section className="card p-5">
      <h2 className="text-lg font-semibold text-white">{a.title}</h2>
      <p className="mb-3 text-sm text-muted">{a.hint}</p>
      {rows.length === 0 ? (
        <p className="rounded-xl bg-white/5 p-3 text-sm text-slate-300">⏳ {a.collecting}</p>
      ) : (
        <>
          {day && day.maeAqi !== null && (
            <p className="mb-3 text-sm text-slate-200">
              <RichText parts={a.summary(fmt(day.maeAqi, 0, lang), pct(day.categoryHit))} />
            </p>
          )}
          <div className="overflow-x-auto">
            <table className="w-full min-w-[520px] text-sm">
              <thead>
                <tr className="text-left text-xs text-muted">
                  <th className="py-1.5 font-normal" />
                  <th className="py-1.5 text-right font-normal">
                    {a.error} · {a.raw}
                  </th>
                  <th className="py-1.5 text-right font-normal">{a.smart}</th>
                  <th className="py-1.5 text-right font-normal">{a.hit}</th>
                  <th className="py-1.5 text-right font-normal">{a.bias}</th>
                  <th className="py-1.5 text-right font-normal">{a.samples}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((l) => {
                  const hit = l.categoryHit ?? 0;
                  return (
                    <tr key={l.leadHours} className="border-t border-line/50">
                      <td className="py-2 text-slate-300">{a.lead(l.leadHours)}</td>
                      <td className="py-2 text-right tabular-nums text-white">±{fmt(l.maeAqi, 0, lang)}</td>
                      <td
                        className={`py-2 text-right tabular-nums ${
                          (adjustedFor(l.leadHours)?.maeAqi ?? Infinity) < (l.maeAqi ?? 0)
                            ? "text-emerald-300"
                            : "text-muted"
                        }`}
                      >
                        ±{fmt(adjustedFor(l.leadHours)?.maeAqi, 0, lang)}
                      </td>
                      <td className="py-2 text-right">
                        <span className="inline-flex items-center gap-2">
                          <span className="hidden h-1.5 w-16 overflow-hidden rounded-full bg-white/10 sm:inline-block">
                            <span
                              className="block h-full rounded-full"
                              style={{
                                width: `${hit * 100}%`,
                                background: hit >= 0.75 ? "#22c55e" : hit >= 0.5 ? "#eab308" : "#f97316",
                              }}
                            />
                          </span>
                          <span className="tabular-nums text-white">{pct(l.categoryHit)}</span>
                        </span>
                      </td>
                      <td className="py-2 text-right tabular-nums text-muted">
                        {l.biasAqi === null || Math.abs(l.biasAqi) < 1
                          ? "≈0"
                          : `${l.biasAqi > 0 ? "+" : ""}${fmt(l.biasAqi, 0, lang)} (${l.biasAqi > 0 ? a.over : a.under})`}
                      </td>
                      <td className="py-2 text-right tabular-nums text-muted">{l.samples}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          {gain !== null && (
            <p
              className={`mt-3 rounded-xl p-3 text-sm ${
                data.correctionUsed ? "bg-emerald-400/10 text-emerald-100" : "bg-white/5 text-slate-300"
              }`}
            >
              {data.correctionUsed ? <RichText parts={a.better(gain)} /> : a.notBetter}
            </p>
          )}
        </>
      )}
    </section>
  );
}
