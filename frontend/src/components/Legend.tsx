import { LEVELS } from "@/lib/format";
import { t, type Lang } from "@/lib/i18n";

export function Legend({ compact = false, lang = "ru" }: { compact?: boolean; lang?: Lang }) {
  const levels = t(lang).levels;
  return (
    <div className={`flex flex-wrap gap-x-3 gap-y-1.5 ${compact ? "text-[11px]" : "text-xs"} text-muted`}>
      {LEVELS.map((l) => (
        <span key={l.key} className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full" style={{ background: l.color }} />
          {l.from}–{l.to === 500 ? "500+" : l.to} {levels[l.key]}
        </span>
      ))}
    </div>
  );
}
