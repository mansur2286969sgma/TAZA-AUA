import Link from "next/link";

import { AqiBadge } from "@/components/AqiBadge";
import { ErrorState } from "@/components/ErrorState";
import { getRanking } from "@/lib/api";
import { colorForAqi, fmt } from "@/lib/format";

export const dynamic = "force-dynamic";
export const metadata = { title: "Рейтинг городов — Taza Aua" };

const PERIODS = [
  { key: "24h", label: "Сутки" },
  { key: "7d", label: "Неделя" },
  { key: "30d", label: "Месяц" },
];
const WHO = 15;

type Props = { searchParams: Promise<{ period?: string }> };

export default async function RankingPage({ searchParams }: Props) {
  const { period: raw } = await searchParams;
  const period = PERIODS.some((p) => p.key === raw) ? raw! : "7d";
  let data;
  try {
    data = await getRanking(period);
  } catch (e) {
    return <ErrorState title="Нет связи с сервером" message={e instanceof Error ? e.message : ""} />;
  }
  const items = data.items.filter((i) => i.avgPm25 !== null);
  const max = Math.max(WHO * 2, ...items.map((i) => i.avgPm25 ?? 0));
  const aboveWho = items.filter((i) => (i.avgPm25 ?? 0) > WHO).length;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold text-white">Рейтинг городов по PM2.5</h1>
          <p className="text-sm text-muted">
            Средняя концентрация мелкой пыли. В {aboveWho} из {items.length} городов она выше нормы ВОЗ ({WHO} мкг/м³).
          </p>
        </div>
        <div className="flex rounded-xl border border-line p-1 text-sm">
          {PERIODS.map((p) => (
            <Link
              key={p.key}
              href={`/ranking?period=${p.key}`}
              className={`rounded-lg px-4 py-1.5 ${p.key === period ? "bg-accent/15 text-white" : "text-muted hover:text-white"}`}
            >
              {p.label}
            </Link>
          ))}
        </div>
      </div>

      <section className="card divide-y divide-line/60">
        {items.map((item, idx) => {
          const width = ((item.avgPm25 ?? 0) / max) * 100;
          return (
            <Link
              key={item.slug}
              href={`/city/${item.slug}`}
              className="flex items-center gap-3 px-3 py-3 sm:gap-4 sm:px-4 transition hover:bg-white/[0.03]"
            >
              <span className="w-6 text-right text-sm tabular-nums text-muted">{idx + 1}</span>
              <AqiBadge aqi={item.avgAqi} size="sm" />
              <div className="min-w-0 flex-1 sm:w-40 sm:flex-none">
                <div className="font-medium text-white">{item.name}</div>
                <div className="text-xs text-muted">{item.region}</div>
              </div>
              <div className="relative hidden h-3 flex-1 rounded-full bg-white/5 sm:block">
                <div
                  className="absolute inset-y-0 left-0 rounded-full"
                  style={{ width: `${width}%`, background: colorForAqi(item.avgAqi) }}
                />
                <div
                  className="absolute -inset-y-1 w-px bg-accent"
                  style={{ left: `${(WHO / max) * 100}%` }}
                  title="Норма ВОЗ"
                />
              </div>
              <div className="w-24 shrink-0 text-right sm:w-28">
                <div className="font-semibold tabular-nums text-white">{fmt(item.avgPm25, 1)}</div>
                <div className="text-[11px] text-muted">макс. AQI {fmt(item.maxAqi)}</div>
              </div>
            </Link>
          );
        })}
        {items.length === 0 && <p className="p-6 text-center text-sm text-muted">Пока нет данных за этот период.</p>}
      </section>
      <p className="text-xs text-muted">Бирюзовая линия — суточная норма ВОЗ 2021 для PM2.5.</p>
    </div>
  );
}
