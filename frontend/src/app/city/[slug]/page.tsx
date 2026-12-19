import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { Advisor } from "@/components/Advisor";
import { AqiBadge } from "@/components/AqiBadge";
import { ErrorState } from "@/components/ErrorState";
import { ForecastAccuracy } from "@/components/ForecastAccuracy";
import { Heatmap } from "@/components/Heatmap";
import { Legend } from "@/components/Legend";
import { Pollutants } from "@/components/Pollutants";
import { ProfileChart } from "@/components/ProfileChart";
import { StaleBanner } from "@/components/StaleBanner";
import { TelegramCard } from "@/components/TelegramCard";
import { TimelineChart } from "@/components/TimelineChart";
import { WeeklyCard } from "@/components/WeeklyCard";
import { BackendError, getAccuracy, getCity, getStatus } from "@/lib/api";
import { changeLabel, dateTimeLabel, fmt, textColorFor, timeLabel } from "@/lib/format";
import { cityName, regionName, t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";
import type { CityDetail } from "@/lib/types";

export const dynamic = "force-dynamic";

type Props = { params: Promise<{ slug: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { slug } = await params;
  const lang = await getLang();
  try {
    const d = await getCity(slug);
    const name = cityName(d.city, lang);
    const suffix = { ru: "качество воздуха", en: "air quality", kk: "ауа сапасы" }[lang];
    return { title: `${name}: ${suffix} — Taza Aua` };
  } catch {
    return { title: "Taza Aua" };
  }
}

export default async function CityPage({ params }: Props) {
  const { slug } = await params;
  const lang = await getLang();
  const dict = t(lang);
  const c = dict.city;
  let d: CityDetail;
  // Status is optional decoration (Telegram button) — never fail the page because of it.
  const statusPromise = getStatus().catch(() => null);
  const accuracyPromise = getAccuracy(slug).catch(() => null);
  try {
    d = await getCity(slug);
  } catch (e) {
    if (e instanceof BackendError && e.status === 404) notFound();
    return <ErrorState title={dict.errors.offlineTitle} message={dict.errors.offline} />;
  }

  const [status, accuracy] = await Promise.all([statusPromise, accuracyPromise]);
  const bot = status?.telegram;
  const tz = d.tzOffsetHours;
  const cur = d.current;
  const change = changeLabel(d.change24h, lang);
  const s = d.stats;
  const name = cityName(d.city, lang);
  const ug = dict.units.ugm3;

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-3">
        <Link href="/" className="text-sm text-muted hover:text-white">
          {c.back}
        </Link>
        <a
          href={`/api/backend/cities/${d.city.slug}/export.csv?days=30`}
          className="rounded-lg border border-line px-3 py-1.5 text-xs text-slate-300 transition hover:border-accent/50 hover:text-white"
        >
          {c.csv}
        </a>
      </div>

      <StaleBanner ts={cur?.ts} lang={lang} />

      <section className="card grid gap-6 p-4 sm:p-6 md:grid-cols-[auto_1fr]">
        <div className="flex min-w-0 items-center gap-4 sm:gap-6">
          <AqiBadge aqi={cur?.aqi} size="lg" />
          <div className="min-w-0">
            <h1 className="break-words text-2xl font-semibold tracking-tight text-white sm:text-3xl">{name}</h1>
            <div className="text-sm text-muted">{regionName(d.city, lang)}</div>
            <div className="mt-3 text-xl font-medium" style={{ color: textColorFor(cur?.category.color) }}>
              {cur ? dict.levels[cur.category.key] : dict.noData}
            </div>
            <div
              className={`text-sm ${change.tone === "up" ? "text-rose-400" : change.tone === "down" ? "text-emerald-400" : "text-muted"}`}
            >
              {change.text}
            </div>
          </div>
        </div>
        <div className="grid grid-cols-2 gap-3 self-center sm:grid-cols-4">
          <Fact label={c.temperature} value={cur?.temperature != null ? `${fmt(cur.temperature, 0, lang)}°C` : "—"} />
          <Fact
            label={c.wind}
            value={cur?.windSpeed != null ? `${fmt(cur.windSpeed, 0, lang)} ${dict.units.kmh}` : "—"}
          />
          <Fact label={c.next24} value={s.next24hAqiMin != null ? `AQI ${s.next24hAqiMin}–${s.next24hAqiMax}` : "—"} />
          <Fact label={c.dataAt} value={cur ? timeLabel(cur.ts, tz) : "—"} />
        </div>
      </section>

      <div className="grid gap-5 lg:grid-cols-[1fr_420px]">
        <div className="min-w-0 space-y-5">
          <section className="card p-5">
            <div className="mb-3 flex flex-wrap items-end justify-between gap-2">
              <h2 className="text-lg font-semibold text-white">{c.timeline}</h2>
              <Legend compact lang={lang} />
            </div>
            <TimelineChart series={d.series} tz={tz} lang={lang} />
          </section>

          {cur && (
            <section className="card p-5">
              <h2 className="mb-3 text-lg font-semibold text-white">{c.nowInAir}</h2>
              <Pollutants current={cur} lang={lang} />
            </section>
          )}

          <section className="card p-5">
            <h2 className="text-lg font-semibold text-white">{c.calendar}</h2>
            <p className="mb-3 text-sm text-muted">{c.calendarHint}</p>
            <Heatmap days={d.heatmap.slice(-30)} lang={lang} />
          </section>

          <section className="card p-5">
            <h2 className="text-lg font-semibold text-white">{c.worstHours}</h2>
            <p className="mb-3 text-sm text-muted">{c.worstHoursHint}</p>
            <ProfileChart profile={d.hourlyProfile} lang={lang} />
          </section>

          <WeeklyCard key={lang} slug={d.city.slug} lang={lang} />

          {accuracy && <ForecastAccuracy data={accuracy} lang={lang} />}
        </div>

        <div className="min-w-0 space-y-5">
          <Advisor key={lang} slug={d.city.slug} cityName={name} lang={lang} />

          {bot?.enabled && bot.username && (
            <TelegramCard username={bot.username} slug={d.city.slug} cityName={name} lang={lang} />
          )}

          {d.bestWindow && (
            <section className="card p-5">
              <div className="text-xs uppercase tracking-wider text-muted">{c.bestTime}</div>
              <div className="mt-1 text-3xl font-semibold text-white">
                {timeLabel(d.bestWindow.from, tz)}–{timeLabel(d.bestWindow.to, tz)}
              </div>
              <div className="mt-1 text-sm" style={{ color: textColorFor(d.bestWindow.category.color) }}>
                AQI ≈ {d.bestWindow.avgAqi} · {dict.levels[d.bestWindow.category.key]}
              </div>
              <p className="mt-2 text-xs text-muted">{c.bestTimeHint}</p>
            </section>
          )}

          <section className="card grid grid-cols-2 gap-4 p-5">
            <Fact label={c.pm24} value={`${fmt(s.pm25Avg24h, 1, lang)} ${ug}`} />
            <Fact label={c.pm7} value={`${fmt(s.pm25Avg7d, 1, lang)} ${ug}`} />
            <Fact label={c.pm30} value={`${fmt(s.pm25Avg30d, 1, lang)} ${ug}`} />
            <Fact label={c.whoDays} value={s.daysWithData30d ? c.of(s.whoDaysExceeded30d, s.daysWithData30d) : "—"} />
            {s.worst7d && (
              <div className="col-span-2 rounded-xl bg-white/5 p-3 text-sm">
                <span className="text-muted">{c.worstHour}</span>
                <b className="text-white">AQI {s.worst7d.aqi}</b>
                <span className="text-muted"> · {dateTimeLabel(s.worst7d.ts, tz, lang)}</span>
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
