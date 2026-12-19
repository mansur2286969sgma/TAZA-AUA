"use client";

import { useCallback, useEffect, useState } from "react";

import { t, type Lang } from "@/lib/i18n";
import type { Advice, Profile } from "@/lib/types";

const PROFILES: { key: Profile; icon: string }[] = [
  { key: "general", icon: "🙂" },
  { key: "child", icon: "🧒" },
  { key: "sensitive", icon: "🫁" },
  { key: "sport", icon: "🏃" },
  { key: "elderly", icon: "🧓" },
];

export function Advisor({ slug, cityName, lang }: { slug: string; cityName: string; lang: Lang }) {
  const dict = t(lang);
  const a = dict.advisor;
  const [profile, setProfile] = useState<Profile>("general");
  const [question, setQuestion] = useState("");
  const [asked, setAsked] = useState<string | null>(null);
  const [advice, setAdvice] = useState<Advice | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const ask = useCallback(
    async (p: Profile, q: string | null) => {
      setLoading(true);
      setError(null);
      setAsked(q);
      try {
        const response = await fetch(`/api/backend/cities/${slug}/advice`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ profile: p, question: q, lang }),
        });
        const body = await response.json();
        if (!response.ok) throw new Error(body.error ?? a.failed);
        setAdvice(body as Advice);
      } catch (e) {
        setError(e instanceof Error ? e.message : a.failed);
      } finally {
        setLoading(false);
      }
    },
    [slug, lang, a.failed],
  );

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect -- initial advice for the default profile
    ask(profile, null);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- re-ask only when language/city changes
  }, [ask]);

  function pickProfile(p: Profile) {
    setProfile(p);
    ask(p, null);
  }

  function submit(q: string) {
    const text = q.trim();
    if (!text || loading) return;
    ask(profile, text);
    setQuestion("");
  }

  return (
    <section className="card relative overflow-hidden p-5">
      <div className="pointer-events-none absolute -right-20 -top-20 h-56 w-56 rounded-full bg-accent/10 blur-3xl" />
      <div className="flex items-center justify-between gap-3">
        <h2 className="text-lg font-semibold text-white">✨ {a.title}</h2>
        {advice && (
          <span
            className={`rounded-full px-2.5 py-1 text-[11px] ${advice.source === "ai" ? "bg-accent/15 text-accent" : "bg-white/5 text-muted"}`}
          >
            {advice.source === "ai" ? `${dict.ai.badge} · ${advice.model}` : dict.ai.rules}
          </span>
        )}
      </div>
      <p className="mt-1 text-sm text-muted">{a.subtitle(cityName)}</p>

      <div className="mt-4 flex flex-wrap gap-2">
        {PROFILES.map((p) => (
          <button
            key={p.key}
            onClick={() => pickProfile(p.key)}
            disabled={loading}
            className={`rounded-full border px-3 py-1.5 text-sm transition disabled:opacity-60 ${
              profile === p.key
                ? "border-accent/60 bg-accent/15 text-white"
                : "border-line text-slate-300 hover:bg-white/5"
            }`}
          >
            {p.icon} {a.profiles[p.key]}
          </button>
        ))}
      </div>

      <div className="mt-4 min-h-[120px] rounded-xl border border-line bg-panel-2/70 p-4">
        {asked && (
          <div className="mb-2 text-xs text-muted">
            {a.question}: «{asked}»
          </div>
        )}
        {loading ? (
          <div className="space-y-2">
            {[80, 95, 70].map((w) => (
              <div key={w} className="h-3 animate-pulse rounded bg-white/10" style={{ width: `${w}%` }} />
            ))}
          </div>
        ) : error ? (
          <p className="text-sm text-rose-300">{error}</p>
        ) : advice ? (
          <>
            <div className="space-y-1.5 whitespace-pre-line text-[15px] leading-relaxed text-slate-100">
              {advice.text}
            </div>
            {advice.note && <p className="mt-3 text-xs text-amber-300/90">{advice.note}</p>}
          </>
        ) : null}
      </div>

      <form
        className="mt-3 flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          submit(question);
        }}
      >
        <input
          value={question}
          onChange={(e) => setQuestion(e.target.value)}
          maxLength={300}
          placeholder={a.placeholder}
          className="w-full rounded-lg border border-line bg-panel-2 px-3 py-2 text-sm outline-none placeholder:text-muted focus:border-accent/60"
        />
        <button
          type="submit"
          disabled={loading || !question.trim()}
          className="shrink-0 rounded-lg bg-accent px-4 text-sm font-medium text-ink transition hover:brightness-110 disabled:opacity-40"
        >
          {a.ask}
        </button>
      </form>
      <div className="mt-2 flex flex-wrap gap-2">
        {a.suggestions.map((s) => (
          <button
            key={s}
            onClick={() => submit(s)}
            disabled={loading}
            className="text-xs text-accent/80 hover:text-accent disabled:opacity-50"
          >
            {s}
          </button>
        ))}
      </div>
      <p className="mt-4 text-[11px] text-muted">{a.disclaimer}</p>
    </section>
  );
}
