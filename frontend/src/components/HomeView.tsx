"use client";

import Link from "next/link";
import { useState } from "react";

import { changeLabel, fmt, timeLabel } from "@/lib/format";
import { cityName, regionName, t, type Lang } from "@/lib/i18n";
import type { CityCard } from "@/lib/types";

import { AqiBadge } from "./AqiBadge";
import { CityMap } from "./CityMap";
import { Digest } from "./Digest";
import { Legend } from "./Legend";

type Sort = "aqi" | "name";

export function HomeView({ cities, lang }: { cities: CityCard[]; lang: Lang }) {
  const dict = t(lang);
  const h = dict.home;
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("aqi");
  const [selected, setSelected] = useState<string | null>(null);

  const withData = cities.filter((c) => c.current);
  const worst = withData.reduce<CityCard | null>((a, c) => (!a || c.current!.aqi > a.current!.aqi ? c : a), null);
  const best = withData.reduce<CityCard | null>((a, c) => (!a || c.current!.aqi < a.current!.aqi ? c : a), null);
  const unhealthy = withData.filter((c) => c.current!.aqi > 100).length;
  const updated = withData[0]?.current?.ts;

  const q = query.trim().toLowerCase();
  const list = cities
    .filter(
      (c) =>
        !q ||
        c.name.toLowerCase().includes(q) ||
        c.nameEn.toLowerCase().includes(q) ||
        c.region.toLowerCase().includes(q) ||
        regionName(c, lang).toLowerCase().includes(q),
    )
    .sort((a, b) =>
      sort === "name"
        ? cityName(a, lang).localeCompare(cityName(b, lang), lang)
        : (b.current?.aqi ?? -1) - (a.current?.aqi ?? -1),
    );

  return (
    <div className="space-y-5">
      <section className="grid gap-3 md:grid-cols-4">
        <div className="card p-4 md:col-span-1">
          <div className="text-xs uppercase tracking-wider text-muted">{h.nowInKz}</div>
          <div className="mt-1 text-2xl font-semibold text-white">
            {unhealthy} <span className="text-base font-normal text-muted">{h.ofCities(withData.length)}</span>
          </div>
          <div className="text-sm text-muted">{h.above100}</div>
        </div>
        <StatLink label={h.worst} city={worst} lang={lang} />
        <StatLink label={h.best} city={best} lang={lang} />
        <div className="card p-4">
          <div className="text-xs uppercase tracking-wider text-muted">{h.updated}</div>
          <div className="mt-1 text-2xl font-semibold text-white">{updated ? timeLabel(updated) : "—"}</div>
          <div className="text-sm text-muted">{h.hourly}</div>
        </div>
      </section>

      <Digest lang={lang} />

      <section className="grid gap-4 lg:grid-cols-[1fr_360px]">
        <div className="card flex h-[620px] min-w-0 flex-col overflow-hidden p-2">
          <div className="min-h-0 flex-1">
            <CityMap cities={cities} selected={selected} onSelect={setSelected} lang={lang} />
          </div>
          <div className="px-2 pb-1 pt-2">
            <Legend compact lang={lang} />
          </div>
        </div>

        <aside className="card flex h-[620px] min-w-0 flex-col p-3">
          <div className="flex gap-2">
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={h.search}
              className="w-full rounded-lg border border-line bg-panel-2 px-3 py-2 text-sm outline-none placeholder:text-muted focus:border-accent/60"
            />
            <button
              onClick={() => setSort(sort === "aqi" ? "name" : "aqi")}
              className="shrink-0 rounded-lg border border-line px-3 text-xs text-slate-300 hover:bg-white/5"
              title="Sort"
            >
              {sort === "aqi" ? h.sortAqi : h.sortName}
            </button>
          </div>
          <ul className="mt-3 min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
            {list.map((c) => {
              const change = changeLabel(c.change24h, lang);
              return (
                <li key={c.slug}>
                  <div
                    className={`flex items-center gap-3 rounded-xl p-2 transition hover:bg-white/5 ${selected === c.slug ? "bg-white/5 ring-1 ring-accent/40" : ""}`}
                  >
                    <button
                      onClick={() => setSelected(c.slug)}
                      className="flex min-w-0 flex-1 items-center gap-3 text-left"
                    >
                      <AqiBadge aqi={c.current?.aqi} />
                      <span className="min-w-0">
                        <span className="block truncate font-medium text-white">{cityName(c, lang)}</span>
                        <span className="block truncate text-xs text-muted">
                          {c.current
                            ? `${dict.levels[c.current.category.key]} · PM2.5 ${fmt(c.current.pm25, 1, lang)}`
                            : dict.noData}
                        </span>
                      </span>
                    </button>
                    <span className="flex shrink-0 flex-col items-end gap-0.5">
                      <span
                        className={`text-[11px] ${change.tone === "up" ? "text-rose-400" : change.tone === "down" ? "text-emerald-400" : "text-muted"}`}
                      >
                        {change.tone === "up" ? "▲" : change.tone === "down" ? "▼" : "•"} {c.change24h ?? ""}
                      </span>
                      <Link href={`/city/${c.slug}`} className="text-xs text-accent hover:underline">
                        {h.open}
                      </Link>
                    </span>
                  </div>
                </li>
              );
            })}
            {list.length === 0 && <li className="p-4 text-center text-sm text-muted">{h.nothing}</li>}
          </ul>
        </aside>
      </section>
    </div>
  );
}

function StatLink({ label, city, lang }: { label: string; city: CityCard | null; lang: Lang }) {
  return (
    <Link
      href={city ? `/city/${city.slug}` : "#"}
      className="card flex items-center gap-3 p-4 transition hover:border-accent/40"
    >
      <AqiBadge aqi={city?.current?.aqi} />
      <div className="min-w-0">
        <div className="text-xs uppercase tracking-wider text-muted">{label}</div>
        <div className="truncate text-lg font-semibold text-white">{city ? cityName(city, lang) : "—"}</div>
        <div className="truncate text-sm text-muted">
          {city?.current ? t(lang).levels[city.current.category.key] : ""}
        </div>
      </div>
    </Link>
  );
}
