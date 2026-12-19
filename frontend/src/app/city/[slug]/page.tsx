import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { Advisor } from "@/components/Advisor";
import { AqiBadge } from "@/components/AqiBadge";
import { ErrorState } from "@/components/ErrorState";
import { Heatmap } from "@/components/Heatmap";
import { Legend } from "@/components/Legend";
import { Pollutants } from "@/components/Pollutants";
import { ProfileChart } from "@/components/ProfileChart";
import { TimelineChart } from "@/components/TimelineChart";
import { BackendError, getCity } from "@/lib/api";
import { changeLabel, dateTimeLabel, fmt, timeLabel } from "@/lib/format";
import type { CityDetail } from "@/lib/types";

export const dynamic = "force-dynamic";

type Props = { params: Promise<{ slug: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { slug } = await params;
  try {
    const d = await getCity(slug);
    return { title: `${d.city.name}: качество воздуха — Taza Aua` };
  } catch {
    return { title: "Город — Taza Aua" };
  }
}

export default async function CityPage({ params }: Props) {
  const { slug } = await params;
  let d: CityDetail;
  try {
    d = await getCity(slug);
  } catch (e) {
    if (e instanceof BackendError && e.status === 404) notFound();
    return <ErrorState title="Нет связи с сервером" message={e instanceof Error ? e.message : "Неизвестная ошибка"} />;
  }

  const tz = d.tzOffsetHours;
  const cur = d.current;
  const change = changeLabel(d.change24h);
  const s = d.stats;

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-3">
        <Link href="/" className="text-sm text-muted hover:text-white">
          ← все города
        </Link>
        <a
          href={`/api/backend/cities/${d.city.slug}/export.csv?days=30`}
          className="rounded-lg border border-line px-3 py-1.5 text-xs text-slate-300 transition hover:border-accent/50 hover:text-white"
        >
          ⬇ Скачать CSV за 30 дней
        </a>
      </div>

      <section className="card grid gap-6 p-6 md:grid-cols-[auto_1fr]">
        <div className="flex items-center gap-6">
          <AqiBadge aqi={cur?.aqi} size="lg" />
          <div>
            <h1 className="text-3xl font-semibold tracking-tight text-white">{d.city.name}</h1>
            <div className="text-sm text-muted">{d.city.region}</div>
            <div className="mt-3 text-xl font-medium" style={{ color: cur?.category.color }}>
              {cur?.category.label ?? "нет данных"}
            </div>
            <div
              className={`text-sm ${change.tone === "up" ? "text-rose-400" : change.tone === "down" ? "text-emerald-400" : "text-muted"}`}
            >
              {change.text}
            </div>
          </div>
        </div>
        <div className="grid grid-cols-2 gap-3 self-center sm:grid-cols-4">
          <Fact label="Температура" value={cur?.temperature != null ? `${fmt(cur.temperature)}°C` : "—"} />
          <Fact label="Ветер" value={cur?.windSpeed != null ? `${fmt(cur.windSpeed)} км/ч` : "—"} />
          <Fact
            label="Следующие 24 ч"
            value={s.next24hAqiMin != null ? `AQI ${s.next24hAqiMin}–${s.next24hAqiMax}` : "—"}
          />
          <Fact label="Данные на" value={cur ? timeLabel(cur.ts, tz) : "—"} />
        </div>
      </section>

      <div className="grid gap-5 lg:grid-cols-[1fr_420px]">
        <div className="min-w-0 space-y-5">
          <section className="card p-5">
            <div className="mb-3 flex flex-wrap items-end justify-between gap-2">
              <h2 className="text-lg font-semibold text-white">AQI: последние 7 дней и прогноз на 4 дня</h2>
              <Legend compact />
            </div>
            <TimelineChart series={d.series} tz={tz} />
          </section>

          {cur && (
            <section className="card p-5">
              <h2 className="mb-3 text-lg font-semibold text-white">Что в воздухе сейчас</h2>
              <Pollutants current={cur} />
            </section>
          )}

          <section className="card p-5">
            <h2 className="text-lg font-semibold text-white">Календарь смога</h2>
            <p className="mb-3 text-sm text-muted">AQI по часам за последние 30 дней (местное время).</p>
            <Heatmap days={d.heatmap.slice(-30)} />
          </section>

          <section className="card p-5">
            <h2 className="text-lg font-semibold text-white">Когда воздух хуже всего</h2>
            <p className="mb-3 text-sm text-muted">
              Средний PM2.5 по часам суток за последние 30 дней (местное время).
            </p>
            <ProfileChart profile={d.hourlyProfile} />
          </section>
        </div>

        <div className="min-w-0 space-y-5">
          <Advisor slug={d.city.slug} cityName={d.city.name} />

          {d.bestWindow && (
            <section className="card p-5">
              <div className="text-xs uppercase tracking-wider text-muted">Лучшее время для прогулки</div>
              <div className="mt-1 text-3xl font-semibold text-white">
                {timeLabel(d.bestWindow.from, tz)}–{timeLabel(d.bestWindow.to, tz)}
              </div>
              <div className="mt-1 text-sm" style={{ color: d.bestWindow.category.color }}>
                AQI ≈ {d.bestWindow.avgAqi} · {d.bestWindow.category.label}
              </div>
              <p className="mt-2 text-xs text-muted">
                Самые чистые 2 часа в ближайшие сутки (с 07:00 до 22:00) по прогнозу.
              </p>
            </section>
          )}

          <section className="card grid grid-cols-2 gap-4 p-5">
            <Fact label="PM2.5 за 24 ч" value={`${fmt(s.pm25Avg24h, 1)} мкг/м³`} />
            <Fact label="PM2.5 за 7 дней" value={`${fmt(s.pm25Avg7d, 1)} мкг/м³`} />
            <Fact label="PM2.5 за 30 дней" value={`${fmt(s.pm25Avg30d, 1)} мкг/м³`} />
            <Fact
              label="Дней выше нормы ВОЗ"
              value={s.daysWithData30d ? `${s.whoDaysExceeded30d} из ${s.daysWithData30d}` : "—"}
            />
            {s.worst7d && (
              <div className="col-span-2 rounded-xl bg-white/5 p-3 text-sm">
                <span className="text-muted">Худший час недели: </span>
                <b className="text-white">AQI {s.worst7d.aqi}</b>
                <span className="text-muted"> · {dateTimeLabel(s.worst7d.ts, tz)}</span>
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <div className="text-xs text-muted">{label}</div>
      <div className="text-lg font-semibold tabular-nums text-white">{value}</div>
    </div>
  );
}
