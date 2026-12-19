import { getStatus } from "@/lib/api";
import { LEVELS } from "@/lib/format";
import { t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";
import type { Status } from "@/lib/types";

export const dynamic = "force-dynamic";
export const metadata = { title: "About — Taza Aua" };

const TEXT = {
  ru: {
    title: "О проекте",
    intro: (
      <>
        <b className="text-white">Taza Aua</b> («чистый воздух» по-казахски) показывает качество воздуха в 18 крупных
        городах Казахстана: текущий индекс AQI, концентрации загрязнителей, историю, прогноз на 4 дня и ИИ-советы, когда
        безопаснее выходить на улицу. Зимой в Караганде, Темиртау, Астане и других городах с угольным отоплением смог —
        реальная проблема, а данных в удобном виде мало.
      </>
    ),
    scale: "Шкала AQI (США)",
    dataTitle: "Откуда данные и насколько им верить",
    data: [
      <>
        Данные берутся из бесплатного <b className="text-white">Open-Meteo Air Quality API</b>, который отдаёт
        результаты европейской модели <b className="text-white">CAMS</b> (Copernicus). Это <i>модельная оценка</i> для
        точки на карте, а не показания конкретной станции: модель хорошо показывает тренды и смог в целом по городу, но
        может ошибаться в отдельных районах.
      </>,
      <>
        Backend раз в час скачивает данные по каждому городу и хранит их в своей базе, поэтому история со временем
        накапливается. Нормы ВОЗ — рекомендации 2021 года (PM2.5: 15 мкг/м³ в среднем за сутки).
      </>,
      <>
        ИИ-советник получает только сводку данных (AQI, прогноз, лучшее время, профиль человека) и не видит ничего
        лишнего. Если ИИ не подключён или недоступен, советы строятся по правилам — и это честно подписано.
      </>,
    ],
    status: "Состояние системы",
    lastRun: "Последний сбор",
    never: "ещё не было",
    updated: "Городов обновлено",
    runResult: (ok: number, failed: number) => `${ok} ок, ${failed} с ошибкой`,
    hours: "Часов в базе",
    ai: "ИИ",
    aiOn: (m: string | null) => `подключён (${m})`,
    aiOff: "не подключён — режим правил",
    offline: "Backend недоступен.",
    stack: "Стек",
    locale: "ru-RU",
  },
  en: {
    title: "About",
    intro: (
      <>
        <b className="text-white">Taza Aua</b> (“clean air” in Kazakh) shows air quality in 18 major cities of
        Kazakhstan: the current AQI, pollutant levels, history, a 4-day forecast and AI advice on when it is safer to go
        outside. In winter, cities heated with coal — Karaganda, Temirtau, Astana and others — suffer from real smog,
        yet the data is hard to find in a usable form.
      </>
    ),
    scale: "AQI scale (US EPA)",
    dataTitle: "Where the data comes from and how far to trust it",
    data: [
      <>
        Data comes from the free <b className="text-white">Open-Meteo Air Quality API</b>, which serves the European{" "}
        <b className="text-white">CAMS</b> model (Copernicus). These are <i>model estimates</i> for a point on the map,
        not readings from a specific station: the model is good at trends and city-wide smog but can be wrong for
        individual districts.
      </>,
      <>
        Every hour the backend downloads data for each city and stores it in its own database, so the history grows over
        time. WHO limits are the 2021 guidelines (PM2.5: 15 µg/m³ as a 24-hour mean).
      </>,
      <>
        The AI advisor only receives a data summary (AQI, forecast, best time window, the person&apos;s profile) and
        nothing else. When AI is not connected or unavailable, the advice is rule-based — and clearly labelled so.
      </>,
    ],
    status: "System status",
    lastRun: "Last collection",
    never: "not yet",
    updated: "Cities updated",
    runResult: (ok: number, failed: number) => `${ok} ok, ${failed} failed`,
    hours: "Hours stored",
    ai: "AI",
    aiOn: (m: string | null) => `connected (${m})`,
    aiOff: "not connected — rule-based mode",
    offline: "Backend is unavailable.",
    stack: "Tech stack",
    locale: "en-US",
  },
  kk: {
    title: "Жоба туралы",
    intro: (
      <>
        <b className="text-white">Taza Aua</b> («таза ауа») Қазақстанның 18 ірі қаласындағы ауа сапасын көрсетеді:
        қазіргі AQI индексі, ластаушы заттардың концентрациясы, тарих, 4 күндік болжам және далаға қашан шыққан қауіпсіз
        екені туралы ЖИ-кеңестер. Қыста Қарағанды, Теміртау, Астана сияқты көмірмен жылытылатын қалаларда түтін — нақты
        мәселе, ал ыңғайлы деректер аз.
      </>
    ),
    scale: "AQI шкаласы (АҚШ)",
    dataTitle: "Деректер қайдан алынады және оларға қаншалықты сенуге болады",
    data: [
      <>
        Деректер тегін <b className="text-white">Open-Meteo Air Quality API</b> арқылы алынады, ол еуропалық{" "}
        <b className="text-white">CAMS</b> (Copernicus) моделінің нәтижелерін береді. Бұл нақты станцияның көрсеткіші
        емес, картадағы нүктеге арналған <i>модельдік баға</i>: модель қала бойынша жалпы үрдісті және түтінді жақсы
        көрсетеді, бірақ жекелеген аудандарда қателесуі мүмкін.
      </>,
      <>
        Backend сағат сайын әр қала бойынша деректерді жүктеп, өз дерекқорында сақтайды, сондықтан тарих уақыт өте келе
        жинақталады. ДДСҰ нормалары — 2021 жылғы ұсыныстар (PM2.5: тәулігіне орташа 15 мкг/м³).
      </>,
      <>
        ЖИ-кеңесші тек деректер жиынтығын (AQI, болжам, ең қолайлы уақыт, адамның профилі) алады. ЖИ қосылмаса немесе
        қолжетімсіз болса, кеңестер ережелер бойынша беріледі — және бұл ашық көрсетіледі.
      </>,
    ],
    status: "Жүйенің күйі",
    lastRun: "Соңғы жинау",
    never: "әлі болған жоқ",
    updated: "Жаңартылған қалалар",
    runResult: (ok: number, failed: number) => `${ok} сәтті, ${failed} қатемен`,
    hours: "Дерекқордағы сағаттар",
    ai: "ЖИ",
    aiOn: (m: string | null) => `қосылған (${m})`,
    aiOff: "қосылмаған — ережелер режимі",
    offline: "Backend қолжетімсіз.",
    stack: "Технологиялар",
    locale: "ru-RU",
  },
};

export default async function AboutPage() {
  const lang = await getLang();
  const x = TEXT[lang];
  const levels = t(lang).levels;
  let status: Status | null = null;
  try {
    status = await getStatus();
  } catch {
    status = null;
  }

  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <section className="card p-6">
        <h1 className="text-2xl font-semibold text-white">{x.title}</h1>
        <p className="mt-3 leading-relaxed text-slate-300">{x.intro}</p>
      </section>

      <section className="card p-6">
        <h2 className="text-lg font-semibold text-white">{x.scale}</h2>
        <div className="mt-3 overflow-hidden rounded-xl border border-line">
          {LEVELS.map((l) => (
            <div key={l.key} className="flex items-center gap-3 border-b border-line/60 px-4 py-2 last:border-0">
              <span className="h-3 w-3 rounded-full" style={{ background: l.color }} />
              <span className="w-20 tabular-nums text-muted">
                {l.from}–{l.to}
              </span>
              <span className="text-white">{levels[l.key]}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="card space-y-3 p-6 text-sm leading-relaxed text-slate-300">
        <h2 className="text-lg font-semibold text-white">{x.dataTitle}</h2>
        {x.data.map((p, i) => (
          <p key={i}>{p}</p>
        ))}
      </section>

      <section className="card p-6 text-sm">
        <h2 className="mb-3 text-lg font-semibold text-white">{x.status}</h2>
        {status ? (
          <dl className="grid grid-cols-2 gap-y-2">
            <dt className="text-muted">{x.lastRun}</dt>
            <dd className="text-white">
              {status.lastRun ? new Date(status.lastRun.finishedAt).toLocaleString(x.locale) : x.never}
            </dd>
            <dt className="text-muted">{x.updated}</dt>
            <dd className="text-white">
              {status.lastRun ? x.runResult(status.lastRun.okCities, status.lastRun.failedCities) : "—"}
            </dd>
            <dt className="text-muted">{x.hours}</dt>
            <dd className="text-white">{status.storedHours.toLocaleString(x.locale)}</dd>
            <dt className="text-muted">{x.ai}</dt>
            <dd className="text-white">{status.ai.enabled ? x.aiOn(status.ai.model) : x.aiOff}</dd>
          </dl>
        ) : (
          <p className="text-muted">{x.offline}</p>
        )}
      </section>

      <section className="card p-6 text-sm text-slate-300">
        <h2 className="mb-2 text-lg font-semibold text-white">{x.stack}</h2>
        Rust (axum, sqlx, SQLite) · Next.js 16 + React 19 + Tailwind 4 · Leaflet · Docker Compose + Caddy ·
        OpenAI-compatible LLM (Gemini, Ollama/Qwen) · Telegram Bot API · Playwright
      </section>
    </div>
  );
}
