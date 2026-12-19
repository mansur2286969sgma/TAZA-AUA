import { ageMinutes, STALE_AFTER_MIN } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";

/** Warns when the newest data point is older than a few hours (e.g. Open-Meteo outage). */
export function StaleBanner({ ts, lang }: { ts: string | null | undefined; lang: Lang }) {
  if (!ts) return null;
  const age = ageMinutes(ts);
  if (age <= STALE_AFTER_MIN) return null;
  return (
    <div
      role="status"
      className="rounded-xl border border-amber-400/30 bg-amber-400/10 px-4 py-3 text-sm text-amber-200"
    >
      ⚠️ {t(lang).stale(Math.floor(age / 60))}
    </div>
  );
}
