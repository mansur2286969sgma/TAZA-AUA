import { getStatus } from "@/lib/api";
import { LEVELS } from "@/lib/format";
import type { Status } from "@/lib/types";

export const dynamic = "force-dynamic";
export const metadata = { title: "О проекте — Taza Aua" };

export default async function AboutPage() {
  let status: Status | null = null;
  try {
    status = await getStatus();
  } catch {
    status = null;
  }

  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <section className="card p-6">
        <h1 className="text-2xl font-semibold text-white">О проекте</h1>
        <p className="mt-3 leading-relaxed text-slate-300">
          <b className="text-white">Taza Aua</b> («чистый воздух» по-казахски) показывает качество воздуха в 18 крупных
          городах Казахстана: текущий индекс AQI, концентрации загрязнителей, историю, прогноз на 4 дня и ИИ-советы,
          когда безопаснее выходить на улицу. Зимой в Караганде, Темиртау, Астане и других городах с угольным отоплением
          смог — реальная проблема, а данных в удобном виде мало.
        </p>
      </section>

      <section className="card p-6">
        <h2 className="text-lg font-semibold text-white">Шкала AQI (США)</h2>
        <div className="mt-3 overflow-hidden rounded-xl border border-line">
          {LEVELS.map((l) => (
            <div key={l.key} className="flex items-center gap-3 border-b border-line/60 px-4 py-2 last:border-0">
              <span className="h-3 w-3 rounded-full" style={{ background: l.color }} />
              <span className="w-20 tabular-nums text-muted">
                {l.from}–{l.to === 500 ? "500" : l.to}
              </span>
              <span className="text-white">{l.label}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="card space-y-3 p-6 text-sm leading-relaxed text-slate-300">
        <h2 className="text-lg font-semibold text-white">Откуда данные и насколько им верить</h2>
        <p>
          Данные берутся из бесплатного <b className="text-white">Open-Meteo Air Quality API</b>, который отдаёт
          результаты европейской модели <b className="text-white">CAMS</b> (Copernicus). Это <i>модельная оценка</i> для
          точки на карте, а не показания конкретной станции: модель хорошо показывает тренды и смог в целом по городу,
          но может ошибаться в отдельных районах.
        </p>
        <p>
          Backend раз в час скачивает данные по каждому городу и хранит их в своей базе, поэтому история со временем
          накапливается. Нормы ВОЗ — рекомендации 2021 года (PM2.5: 15 мкг/м³ в среднем за сутки).
        </p>
        <p>
          ИИ-советник получает только сводку данных (AQI, прогноз, лучшее время, профиль человека) и не видит ничего
          лишнего. Если ИИ не подключён или недоступен, советы строятся по правилам — и это честно подписано.
        </p>
      </section>

      <section className="card p-6 text-sm">
        <h2 className="mb-3 text-lg font-semibold text-white">Состояние системы</h2>
        {status ? (
          <dl className="grid grid-cols-2 gap-y-2">
            <dt className="text-muted">Последний сбор</dt>
            <dd className="text-white">
              {status.lastRun ? new Date(status.lastRun.finishedAt).toLocaleString("ru-RU") : "ещё не было"}
            </dd>
            <dt className="text-muted">Городов обновлено</dt>
            <dd className="text-white">
              {status.lastRun ? `${status.lastRun.okCities} ок, ${status.lastRun.failedCities} с ошибкой` : "—"}
            </dd>
            <dt className="text-muted">Часов в базе</dt>
            <dd className="text-white">{status.storedHours.toLocaleString("ru-RU")}</dd>
            <dt className="text-muted">ИИ</dt>
            <dd className="text-white">
              {status.ai.enabled ? `подключён (${status.ai.model})` : "не подключён — режим правил"}
            </dd>
          </dl>
        ) : (
          <p className="text-muted">Backend недоступен.</p>
        )}
      </section>

      <section className="card p-6 text-sm text-slate-300">
        <h2 className="mb-2 text-lg font-semibold text-white">Стек</h2>
        Rust (axum, sqlx, SQLite) · Next.js 16 + React 19 + Tailwind 4 · Leaflet · Docker Compose · любой
        OpenAI-совместимый LLM (Gemini, Ollama/Qwen и др.)
      </section>
    </div>
  );
}
