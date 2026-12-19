import { t, type Lang } from "@/lib/i18n";

export function TelegramCard({
  username,
  slug,
  cityName,
  lang,
}: {
  username: string;
  slug: string;
  cityName: string;
  lang: Lang;
}) {
  const dict = t(lang).telegram;
  return (
    <section className="card p-5">
      <div className="flex items-center gap-2">
        <span className="text-xl">🔔</span>
        <h2 className="font-semibold text-white">{dict.title}</h2>
      </div>
      <p className="mt-2 text-sm text-muted">{dict.text(cityName)}</p>
      <a
        href={`https://t.me/${encodeURIComponent(username)}?start=${encodeURIComponent(slug)}`}
        target="_blank"
        rel="noopener noreferrer"
        className="mt-3 inline-flex items-center gap-2 rounded-lg bg-[#1a7ab0] px-4 py-2 text-sm font-medium text-white transition hover:brightness-110"
      >
        <svg viewBox="0 0 24 24" className="h-4 w-4 fill-current" aria-hidden>
          <path d="M9.04 15.6 8.9 19.5c.4 0 .58-.17.8-.38l1.92-1.84 3.98 2.92c.73.4 1.25.19 1.45-.68l2.63-12.33c.27-1.25-.45-1.74-1.16-1.48L3.06 11.6c-1.22.48-1.2 1.16-.21 1.47l3.94 1.23 9.15-5.77c.43-.28.82-.13.5.16" />
        </svg>
        {dict.button}
      </a>
    </section>
  );
}
