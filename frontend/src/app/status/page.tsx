import { getStatus } from "@/lib/api";
import { dateTimeLabel, fmt } from "@/lib/format";
import { type Lang } from "@/lib/i18n";
import { getLang } from "@/lib/lang";
import type { Status } from "@/lib/types";

export const dynamic = "force-dynamic";
export const metadata = { title: "Status — Taza Aua" };

type Level = "ok" | "degraded" | "down";

const TEXT = {
  ru: {
    title: "Состояние системы",
    ok: "Всё работает",
    degraded: "Частичный сбой",
    down: "Сервер данных недоступен",
    okHint: "Данные свежие, последний сбор прошёл без ошибок.",
    degradedHint: "Сайт работает, но данные устарели или часть городов не обновилась.",
    downHint: "Сайт не может связаться с backend. Показать данные сейчас нельзя.",
    data: "Данные",
    latest: "Последний час с данными",
    collector: "Сборщик данных",
    lastRun: "Последний запуск",
    result: "Городов обновлено",
    error: "Последняя ошибка",
    ai: "ИИ-советник",
    telegram: "Telegram-бот",
    on: "включён",
    off: "выключен",
    rules: "выключен — советы по правилам",
    service: "Сервис",
    version: "Версия",
    stored: "Часов в базе",
    of: "из 18",
    ago: (m: number) => (m < 60 ? `${m} мин назад` : `${Math.floor(m / 60)} ч назад`),
    uptime: (h: number) => (h < 24 ? `${h} ч` : `${Math.floor(h / 24)} дн ${h % 24} ч`),
    uptimeLabel: "Работает без перезапуска",
  },
  en: {
    title: "System status",
    ok: "All systems operational",
    degraded: "Partial outage",
    down: "Data server unavailable",
    okHint: "Data is fresh and the last collection had no errors.",
    degradedHint: "The site works, but data is stale or some cities were not updated.",
    downHint: "The site cannot reach the backend. Data cannot be shown right now.",
    data: "Data",
    latest: "Newest hour with data",
    collector: "Data collector",
    lastRun: "Last run",
    result: "Cities updated",
    error: "Last error",
    ai: "AI advisor",
    telegram: "Telegram bot",
    on: "on",
    off: "off",
    rules: "off — rule-based advice",
    service: "Service",
    version: "Version",
    stored: "Hours stored",
    of: "of 18",
    ago: (m: number) => (m < 60 ? `${m} min ago` : `${Math.floor(m / 60)} h ago`),
    uptime: (h: number) => (h < 24 ? `${h} h` : `${Math.floor(h / 24)} d ${h % 24} h`),
    uptimeLabel: "Uptime",
  },
  kk: {
    title: "Жүйенің күйі",
    ok: "Барлығы жұмыс істеп тұр",
    degraded: "Ішінара ақау",
    down: "Деректер сервері қолжетімсіз",
    okHint: "Деректер жаңа, соңғы жинау қатесіз өтті.",
    degradedHint: "Сайт жұмыс істейді, бірақ деректер ескірген немесе кейбір қалалар жаңартылмаған.",
    downHint: "Сайт backend-ке қосыла алмай тұр. Деректерді қазір көрсету мүмкін емес.",
    data: "Деректер",
    latest: "Деректері бар соңғы сағат",
    collector: "Деректер жинағыш",
    lastRun: "Соңғы іске қосу",
    result: "Жаңартылған қалалар",
    error: "Соңғы қате",
    ai: "ЖИ-кеңесші",
    telegram: "Telegram-бот",
    on: "қосулы",
    off: "өшірулі",
    rules: "өшірулі — ережелер бойынша кеңес",
    service: "Сервис",
    version: "Нұсқа",
    stored: "Дерекқордағы сағаттар",
    of: "/ 18",
    ago: (m: number) => (m < 60 ? `${m} мин бұрын` : `${Math.floor(m / 60)} сағ бұрын`),
    uptime: (h: number) => (h < 24 ? `${h} сағ` : `${Math.floor(h / 24)} күн ${h % 24} сағ`),
    uptimeLabel: "Қайта іске қосусыз жұмыс",
  },
} satisfies Record<Lang, object>;

function overall(status: Status | null): Level {
  if (!status) return "down";
  if (status.freshness.stale || !status.lastRun || status.lastRun.failedCities > 0) return "degraded";
  return "ok";
}

const LEVEL_STYLE: Record<Level, { dot: string; box: string }> = {
  ok: { dot: "bg-emerald-400", box: "border-emerald-400/30 bg-emerald-400/10" },
  degraded: { dot: "bg-amber-400", box: "border-amber-400/30 bg-amber-400/10" },
  down: { dot: "bg-rose-400", box: "border-rose-400/30 bg-rose-400/10" },
};

export default async function StatusPage() {
  const lang = await getLang();
  const x = TEXT[lang];
  const status = await getStatus().catch(() => null);
  const level = overall(status);

  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <h1 className="text-2xl font-semibold text-white">{x.title}</h1>

      <section className={`rounded-2xl border p-5 ${LEVEL_STYLE[level].box}`} role="status">
        <div className="flex items-center gap-3">
          <span className={`h-3 w-3 rounded-full ${LEVEL_STYLE[level].dot}`} aria-hidden />
          <span className="text-lg font-semibold text-white">{x[level]}</span>
        </div>
        <p className="mt-1 text-sm text-slate-200">{x[`${level}Hint`]}</p>
      </section>

      {status && (
        <div className="grid gap-4 sm:grid-cols-2">
          <Card title={x.data}>
            <Row label={x.latest}>
              {status.freshness.latestObservation ? dateTimeLabel(status.freshness.latestObservation, 5, lang) : "—"}
              {status.freshness.ageMinutes !== null && (
                <span className="text-muted"> · {x.ago(status.freshness.ageMinutes)}</span>
              )}
            </Row>
            <Row label={x.stored}>{fmt(status.storedHours, 0, lang)}</Row>
          </Card>

          <Card title={x.collector}>
            <Row label={x.lastRun}>
              {status.lastRun
                ? new Date(status.lastRun.finishedAt).toLocaleString(lang === "en" ? "en-GB" : "ru-RU")
                : "—"}
            </Row>
            <Row label={x.result}>{status.lastRun ? `${status.lastRun.okCities} ${x.of}` : "—"}</Row>
            {status.lastRun?.error && (
              <Row label={x.error}>
                <span className="break-all text-amber-200">{status.lastRun.error}</span>
              </Row>
            )}
          </Card>

          <Card title={x.ai}>
            <Row label="">{status.ai.enabled ? `${x.on} · ${status.ai.model}` : x.rules}</Row>
          </Card>

          <Card title={x.telegram}>
            <Row label="">
              {status.telegram.enabled && status.telegram.username ? `${x.on} · @${status.telegram.username}` : x.off}
            </Row>
          </Card>

          <Card title={x.service}>
            <Row label={x.version}>{status.version}</Row>
            <Row label={x.uptimeLabel}>{x.uptime(Math.floor(status.uptimeSeconds / 3600))}</Row>
          </Card>
        </div>
      )}
    </div>
  );
}

function Card({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="card p-5">
      <h2 className="mb-2 font-semibold text-white">{title}</h2>
      <dl className="space-y-1.5 text-sm">{children}</dl>
    </section>
  );
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-wrap justify-between gap-x-4">
      {label && <dt className="text-muted">{label}</dt>}
      <dd className="text-slate-100">{children}</dd>
    </div>
  );
}
