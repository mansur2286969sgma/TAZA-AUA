import { colorForAqi, fmt } from "@/lib/format";

const MONTHS = ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];

function dateLabel(date: string) {
  const [, m, d] = date.split("-").map(Number);
  return `${d} ${MONTHS[m - 1]}`;
}

/** Day × hour AQI grid ("smog calendar") for the last 30 days, local time. */
export function Heatmap({ days }: { days: { date: string; hours: (number | null)[] }[] }) {
  if (days.length === 0) return <p className="text-sm text-muted">Пока мало данных.</p>;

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
            <span className="text-right">ср.</span>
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
              <span className="text-right text-[11px] tabular-nums" style={{ color: colorForAqi(averages[i]) }}>
                {fmt(averages[i])}
              </span>
            </div>
          ))}
        </div>
      </div>
      {worst && best && (
        <p className="mt-3 text-sm text-muted">
          Самый грязный день — <b className="text-white">{dateLabel(worst.date)}</b> (средний AQI {fmt(worst.avg)}),
          самый чистый — <b className="text-white">{dateLabel(best.date)}</b> (AQI {fmt(best.avg)}). Наведите на клетку,
          чтобы увидеть значение.
        </p>
      )}
    </div>
  );
}
