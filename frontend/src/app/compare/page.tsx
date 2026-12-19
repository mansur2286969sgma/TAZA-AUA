import Link from "next/link";

import { AqiBadge } from "@/components/AqiBadge";
import { COLORS, CompareChart } from "@/components/CompareChart";
import { ErrorState } from "@/components/ErrorState";
import { getCities, getCity } from "@/lib/api";
import { fmt, textColorFor } from "@/lib/format";
import { cityName, t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";
import type { CityDetail } from "@/lib/types";

export const dynamic = "force-dynamic";
export const metadata = { title: "Compare — Taza Aua" };

type Props = { searchParams: Promise<{ a?: string; b?: string }> };

export default async function ComparePage({ searchParams }: Props) {
  const params = await searchParams;
  const lang = await getLang();
  const dict = t(lang);
  const c = dict.compare;

  let a: CityDetail;
  let b: CityDetail;
  let options: { slug: string; label: string }[];
  try {
    const cities = await getCities();
    options = cities
      .map((x) => ({ slug: x.slug, label: cityName(x, lang) }))
      .sort((p, q) => p.label.localeCompare(q.label, lang));
    const known = new Set(cities.map((x) => x.slug));
    const slugA = known.has(params.a ?? "") ? params.a! : "karaganda";
    const slugB =
      known.has(params.b ?? "") && params.b !== slugA ? params.b! : slugA === "almaty" ? "astana" : "almaty";
    [a, b] = await Promise.all([getCity(slugA), getCity(slugB)]);
  } catch {
    return <ErrorState title={dict.errors.offlineTitle} message={dict.errors.offline} />;
  }

  const pair = [a, b];
  const names = pair.map((d) => cityName(d.city, lang));
  const week = pair.map((d) => d.stats.pm25Avg7d);
  let verdict = c.same;
  if (week[0] !== null && week[1] !== null && Math.max(week[0], week[1]) > 0) {
    const [hi, lo] = week[0] > week[1] ? [0, 1] : [1, 0];
    const pct = Math.round((1 - week[lo]! / week[hi]!) * 100);
    if (pct >= 5) verdict = c.cleaner(names[lo], pct);
  }

  const rows: { label: string; get: (d: CityDetail) => string }[] = [
    { label: c.rows.aqi, get: (d) => fmt(d.current?.aqi, 0, lang) },
    { label: c.rows.pm24, get: (d) => `${fmt(d.stats.pm25Avg24h, 1, lang)} ${dict.units.ugm3}` },
    { label: c.rows.pm7, get: (d) => `${fmt(d.stats.pm25Avg7d, 1, lang)} ${dict.units.ugm3}` },
    { label: c.rows.pm30, get: (d) => `${fmt(d.stats.pm25Avg30d, 1, lang)} ${dict.units.ugm3}` },
    {
      label: c.rows.who,
      get: (d) => (d.stats.daysWithData30d ? dict.city.of(d.stats.whoDaysExceeded30d, d.stats.daysWithData30d) : "—"),
    },
    { label: c.rows.worst, get: (d) => fmt(d.stats.worst7d?.aqi, 0, lang) },
  ];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold text-white">{c.title}</h1>
          <p className="text-sm text-muted">{c.subtitle}</p>
        </div>
        <form className="flex flex-wrap items-center gap-2 text-sm">
          {(["a", "b"] as const).map((key, k) => (
            <select
              key={key}
              name={key}
              aria-label={k === 0 ? c.cityA : c.cityB}
              defaultValue={pair[k].city.slug}
              className="rounded-lg border border-line bg-panel-2 px-3 py-2 text-white outline-none focus:border-accent/60"
              style={{ borderLeft: `4px solid ${COLORS[k]}` }}
            >
              {options.map((o) => (
                <option key={o.slug} value={o.slug}>
                  {o.label}
                </option>
              ))}
            </select>
          ))}
          <button className="rounded-lg bg-accent px-4 py-2 font-medium text-ink hover:brightness-110">
            {c.button}
          </button>
        </form>
      </div>

      <section className="grid gap-4 md:grid-cols-2">
        {pair.map((d, k) => (
          <Link
            key={d.city.slug}
            href={`/city/${d.city.slug}`}
            className="card flex items-center gap-4 p-5 transition hover:border-accent/40"
            style={{ borderTop: `3px solid ${COLORS[k]}` }}
          >
            <AqiBadge aqi={d.current?.aqi} />
            <div>
              <div className="text-xl font-semibold text-white">{names[k]}</div>
              <div className="text-sm" style={{ color: textColorFor(d.current?.category.color) }}>
                {c.now}: {d.current ? dict.levels[d.current.category.key] : dict.noData}
              </div>
            </div>
          </Link>
        ))}
      </section>

      <section className="card p-5">
        <div className="mb-3 flex flex-wrap items-center gap-4 text-sm">
          {names.map((n, k) => (
            <span key={n} className="inline-flex items-center gap-2">
              <span className="inline-block h-1 w-6 rounded" style={{ background: COLORS[k] }} />
              <span className="text-white">{n}</span>
            </span>
          ))}
          <span className="text-xs text-muted">
            — — {dict.chart.forecast} · ━ {dict.chart.whoLine}
          </span>
        </div>
        <CompareChart
          a={{ name: names[0], points: a.series }}
          b={{ name: names[1], points: b.series }}
          tz={a.tzOffsetHours}
          lang={lang}
        />
        <p className="mt-3 text-sm text-slate-200">{verdict}</p>
      </section>

      <section className="card overflow-hidden">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-line text-left text-muted">
              <th className="px-4 py-3 font-normal" />
              {names.map((n, k) => (
                <th key={n} className="px-4 py-3 text-right font-semibold" style={{ color: COLORS[k] }}>
                  {n}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.label} className="border-b border-line/50 last:border-0">
                <td className="px-4 py-2.5 text-muted">{r.label}</td>
                {pair.map((d) => (
                  <td key={d.city.slug} className="px-4 py-2.5 text-right tabular-nums text-white">
                    {r.get(d)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
