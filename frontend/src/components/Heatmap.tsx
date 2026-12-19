import { colorForAqi, fmt, shortDate, textColorForAqi } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";

import { RichText } from "./RichText";

/** Day × hour AQI grid ("smog calendar") for the last 30 days, local time. */
export function Heatmap({ days, lang }: { days: { date: string; hours: (number | null)[] }[]; lang: Lang }) {
  const dict = t(lang);
  const dateLabel = (date: string) => shortDate(date, lang);
  if (days.length === 0) return <p className="text-sm text-muted">{dict.chart.fewData}</p>;

  const averages = days.map((d) => {
    const values = d.hours.filter((v): v is number => v !== null);
    return values.length >= 18 ? values.reduce((a, b) => a + b, 0) / values.length : null;
  });
  const full = averages.map((avg, i) => ({ avg, date: days[i].date })).filter((x) => x.avg !== null);
  const worst = full.reduce<(typeof full)[number] | null>((a, x) => (!a || x.avg! > a.avg! ? x : a), null);
  const best = full.reduce<(typeof full)[number] | null>((a, x) => (!a || x.avg! < a.avg! ? x : a), null);

  return (
    <div>
      <div className="overflow-x-auto">
        <div className="min-w-[560px]">
          <div className="mb-1 grid grid-cols-[56px_repeat(24,minmax(0,1fr))_44px] gap-[3px] text-[10px] text-muted">
            <span />
            {Array.from({ length: 24 }, (_, h) => (
              <span key={h} className="text-center">
                {h % 3 === 0 ? String(h).padStart(2, "0") : ""}
              </span>
            ))}
            <span className="text-right">{dict.chart.avg}</span>
          </div>
          {days.map((day, i) => (
            <div key={day.date} className="grid grid-cols-[56px_repeat(24,minmax(0,1fr))_44px] items-center gap-[3px]">
              <span className="text-[11px] tabular-nums text-muted">{dateLabel(day.date)}</span>
              {day.hours.map((v, h) => (
                <span
                  key={h}
                  title={`${dateLabel(day.date)}, ${String(h).padStart(2, "0")}:00 — AQI ${fmt(v)}`}
                  className="h-3.5 rounded-[3px]"
                  style={{
                    background: v === null ? "rgba(255,255,255,0.04)" : colorForAqi(v),
                    opacity: v === null ? 1 : 0.9,
                  }}
                />
              ))}
              <span className="text-right text-[11px] tabular-nums" style={{ color: textColorForAqi(averages[i]) }}>
                {fmt(averages[i])}
              </span>
            </div>
          ))}
        </div>
      </div>
      {worst && best && (
        <p className="mt-3 text-sm text-muted">
          <RichText
            parts={dict.chart.heatSummary(
              dateLabel(worst.date),
              fmt(worst.avg, 0, lang),
              dateLabel(best.date),
              fmt(best.avg, 0, lang),
            )}
          />
        </p>
      )}
    </div>
  );
}
