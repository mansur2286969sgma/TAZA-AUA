"use client";

import { useEffect, useState } from "react";

import { t, type Lang } from "@/lib/i18n";
import type { Advice } from "@/lib/types";

export function Digest({ lang }: { lang: Lang }) {
  const dict = t(lang);
  const [digest, setDigest] = useState<Advice | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    fetch(`/api/backend/digest?lang=${lang}`)
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((d: Advice) => !cancelled && setDigest(d))
      .catch(() => !cancelled && setFailed(true));
    return () => {
      cancelled = true;
    };
  }, [lang]);

  if (failed) return null;

  return (
    <section className="card relative overflow-hidden p-4 sm:p-5">
      <div className="pointer-events-none absolute -left-16 -top-20 h-48 w-48 rounded-full bg-accent/10 blur-3xl" />
      <div className="mb-2 flex items-center justify-between gap-3">
        <h2 className="font-semibold text-white">✨ {dict.digest.title}</h2>
        {digest && (
          <span
            className={`rounded-full px-2.5 py-1 text-[11px] ${digest.source === "ai" ? "bg-accent/15 text-accent" : "bg-white/5 text-muted"}`}
          >
            {digest.source === "ai" ? `${dict.ai.badge} · ${digest.model}` : dict.ai.rules}
          </span>
        )}
      </div>
      {digest ? (
        <>
          <div className="whitespace-pre-line text-sm leading-relaxed text-slate-200">{digest.text}</div>
          {digest.note && <p className="mt-2 text-xs text-amber-300/90">{digest.note}</p>}
        </>
      ) : (
        <div className="space-y-2">
          {[90, 75, 60].map((w) => (
            <div key={w} className="h-3 animate-pulse rounded bg-white/10" style={{ width: `${w}%` }} />
          ))}
        </div>
      )}
    </section>
  );
}
