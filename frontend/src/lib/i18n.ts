export type Lang = "ru" | "en";
export const LANGS: Lang[] = ["ru", "en"];
export const LANG_COOKIE = "lang";

export function parseLang(value: string | undefined | null): Lang {
  return value === "en" ? "en" : "ru";
}

const ru = {
  brandTagline: "таза ауа · чистый воздух",
  nav: { map: "Карта", ranking: "Рейтинг", compare: "Сравнить", about: "О проекте" },
  footer:
    "Данные: Open-Meteo Air Quality API (модель CAMS) · Карта: © OpenStreetMap, © CARTO · Не является медицинской рекомендацией.",
  units: { ugm3: "мкг/м³", kmh: "км/ч" },
  levels: {
    good: "Хорошо",
    moderate: "Умеренно",
    sensitive: "Вредно для чувствительных",
    unhealthy: "Вредно",
    very_unhealthy: "Очень вредно",
    hazardous: "Опасно",
  },
  noData: "нет данных",
  errors: {
    offlineTitle: "Нет связи с сервером",
    offline: "Сервер данных недоступен. Запущен ли backend?",
    loadingTitle: "Собираем данные…",
    loading:
      "Backend только что запустился и скачивает историю за 3 месяца по 18 городам. Обновите страницу через минуту.",
    notFoundTitle: "Страница не найдена",
    notFound: "Такой страницы нет. Вернитесь на карту.",
  },
  stale: (hours: number) =>
    `Данные не обновлялись ${hours} ч — источник может быть временно недоступен. Показаны последние сохранённые значения.`,
  change: {
    none: "нет данных за вчера",
    same: "как вчера",
    up: (n: number) => `+${n} к вчерашнему`,
    down: (n: number) => `${n} к вчерашнему`,
  },
  home: {
    nowInKz: "Сейчас в Казахстане",
    ofCities: (n: number) => `из ${n} городов`,
    above100: "с AQI выше 100",
    worst: "Самый грязный воздух",
    best: "Самый чистый воздух",
    updated: "Обновлено",
    hourly: "данные обновляются каждый час",
    search: "Найти город…",
    sortAqi: "по AQI",
    sortName: "А–Я",
    open: "открыть",
    nothing: "Ничего не найдено",
    more: "Подробнее →",
  },
  digest: { title: "Сводка по Казахстану" },
  telegram: {
    title: "Оповещения о смоге",
    text: (city: string) =>
      `Бот в Telegram напишет, когда в городе ${city} начнётся смог (AQI 150+), и когда воздух снова станет чище. Порог можно поменять командой /threshold.`,
    button: "Подписаться в Telegram",
  },
  ai: { badge: "ИИ", rules: "по правилам" },
  advisor: {
    title: "ИИ-советник",
    subtitle: (city: string) => `Советы для ${city} с учётом текущего воздуха, прогноза и того, кто вы.`,
    profiles: {
      general: "Обычный",
      child: "С ребёнком",
      sensitive: "Астма / сердце",
      sport: "Спорт",
      elderly: "Пожилой",
    },
    question: "Вопрос",
    placeholder: "Спросите что-нибудь о воздухе…",
    ask: "Спросить",
    suggestions: ["Можно ли сегодня бегать на улице?", "Когда лучше проветрить квартиру?", "Нужен ли респиратор?"],
    disclaimer: "Общие рекомендации, не медицинская консультация. При плохом самочувствии обратитесь к врачу.",
    failed: "Не удалось получить совет",
  },
  city: {
    back: "← все города",
    csv: "⬇ Скачать CSV за 30 дней",
    temperature: "Температура",
    wind: "Ветер",
    next24: "Следующие 24 ч",
    dataAt: "Данные на",
    timeline: "AQI: последние 7 дней и прогноз на 4 дня",
    nowInAir: "Что в воздухе сейчас",
    calendar: "Календарь смога",
    calendarHint: "AQI по часам за последние 30 дней (местное время).",
    worstHours: "Когда воздух хуже всего",
    worstHoursHint: "Средний PM2.5 по часам суток за последние 30 дней (местное время).",
    bestTime: "Лучшее время для прогулки",
    bestTimeHint: "Самые чистые 2 часа в ближайшие сутки (с 07:00 до 22:00) по прогнозу.",
    pm24: "PM2.5 за 24 ч",
    pm7: "PM2.5 за 7 дней",
    pm30: "PM2.5 за 30 дней",
    whoDays: "Дней выше нормы ВОЗ",
    of: (a: number, b: number) => `${a} из ${b}`,
    worstHour: "Худший час недели: ",
    notFound: "Город не найден",
  },
  chart: {
    forecastArrow: "прогноз →",
    forecast: "прогноз",
    empty: "Нет данных для графика.",
    whoLine: "норма ВОЗ (сутки) 15 мкг/м³",
    peak: (peak: string, low: string) => [
      `Пик загрязнения обычно около `,
      peak,
      `, чище всего около `,
      low,
      `. В отопительный сезон вечерний пик часто связан с печным отоплением и безветрием.`,
    ],
    avg: "ср.",
    fewData: "Пока мало данных.",
    heatSummary: (worst: string, worstAqi: string, best: string, bestAqi: string) => [
      `Самый грязный день — `,
      worst,
      ` (средний AQI ${worstAqi}), самый чистый — `,
      best,
      ` (AQI ${bestAqi}). Наведите на клетку, чтобы увидеть значение.`,
    ],
  },
  pollutants: {
    pm25: "мелкая пыль, сажа",
    pm10: "крупная пыль",
    no2: "выхлопы, ТЭЦ",
    so2: "сжигание угля",
    o3: "озон",
    co: "угарный газ",
    ratio: (r: string, who: string) => `${r}× от ориентира ВОЗ (${who})`,
  },
  ranking: {
    title: "Рейтинг городов по PM2.5",
    subtitle: (a: number, b: number) =>
      `Средняя концентрация мелкой пыли. В ${a} из ${b} городов она выше нормы ВОЗ (15 мкг/м³).`,
    periods: { "24h": "Сутки", "7d": "Неделя", "30d": "Месяц" },
    maxAqi: "макс. AQI",
    empty: "Пока нет данных за этот период.",
    whoNote: "Бирюзовая линия — суточная норма ВОЗ 2021 для PM2.5.",
    who: "Норма ВОЗ",
  },
  compare: {
    title: "Сравнение городов",
    subtitle: "PM2.5 за последние 7 дней и прогноз на 4 дня.",
    button: "Сравнить",
    vs: "против",
    now: "Сейчас",
    cleaner: (city: string, pct: number) => `За неделю воздух в городе ${city} чище в среднем на ${pct}%.`,
    same: "За неделю уровень PM2.5 в этих городах примерно одинаковый.",
    rows: {
      aqi: "AQI сейчас",
      pm24: "PM2.5 за 24 ч",
      pm7: "PM2.5 за 7 дней",
      pm30: "PM2.5 за 30 дней",
      who: "Дней выше нормы ВОЗ (30 дн.)",
      worst: "Худший AQI за неделю",
    },
  },
  months: ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"],
  weekdays: ["вс", "пн", "вт", "ср", "чт", "пт", "сб"],
};

export type Dict = typeof ru;

const en: Dict = {
  brandTagline: "taza aua · clean air",
  nav: { map: "Map", ranking: "Ranking", compare: "Compare", about: "About" },
  footer: "Data: Open-Meteo Air Quality API (CAMS model) · Map: © OpenStreetMap, © CARTO · Not medical advice.",
  units: { ugm3: "µg/m³", kmh: "km/h" },
  levels: {
    good: "Good",
    moderate: "Moderate",
    sensitive: "Unhealthy for sensitive groups",
    unhealthy: "Unhealthy",
    very_unhealthy: "Very unhealthy",
    hazardous: "Hazardous",
  },
  noData: "no data",
  errors: {
    offlineTitle: "No connection to the server",
    offline: "The data server is unavailable. Is the backend running?",
    loadingTitle: "Collecting data…",
    loading:
      "The backend has just started and is downloading 3 months of history for 18 cities. Refresh the page in a minute.",
    notFoundTitle: "Page not found",
    notFound: "This page does not exist. Go back to the map.",
  },
  stale: (hours: number) =>
    `Data has not been updated for ${hours} h — the source may be temporarily unavailable. Showing the last saved values.`,
  change: {
    none: "no data for yesterday",
    same: "same as yesterday",
    up: (n: number) => `+${n} vs yesterday`,
    down: (n: number) => `${n} vs yesterday`,
  },
  home: {
    nowInKz: "Kazakhstan right now",
    ofCities: (n: number) => `of ${n} cities`,
    above100: "have AQI above 100",
    worst: "Worst air",
    best: "Cleanest air",
    updated: "Updated",
    hourly: "data refreshes every hour",
    search: "Find a city…",
    sortAqi: "by AQI",
    sortName: "A–Z",
    open: "open",
    nothing: "Nothing found",
    more: "Details →",
  },
  digest: { title: "Kazakhstan summary" },
  telegram: {
    title: "Smog alerts",
    text: (city: string) =>
      `The Telegram bot will message you when smog starts in ${city} (AQI 150+) and when the air clears up. Change the threshold with /threshold.`,
    button: "Subscribe in Telegram",
  },
  ai: { badge: "AI", rules: "rule-based" },
  advisor: {
    title: "AI advisor",
    subtitle: (city: string) => `Advice for ${city} based on the current air, the forecast and who you are.`,
    profiles: {
      general: "General",
      child: "With a child",
      sensitive: "Asthma / heart",
      sport: "Sport",
      elderly: "Older adult",
    },
    question: "Question",
    placeholder: "Ask anything about the air…",
    ask: "Ask",
    suggestions: [
      "Can I go running outside today?",
      "When is the best time to air out my home?",
      "Do I need a respirator?",
    ],
    disclaimer: "General guidance, not medical advice. If you feel unwell, see a doctor.",
    failed: "Could not get advice",
  },
  city: {
    back: "← all cities",
    csv: "⬇ Download 30-day CSV",
    temperature: "Temperature",
    wind: "Wind",
    next24: "Next 24 h",
    dataAt: "Data as of",
    timeline: "AQI: last 7 days and 4-day forecast",
    nowInAir: "What is in the air now",
    calendar: "Smog calendar",
    calendarHint: "Hourly AQI for the last 30 days (local time).",
    worstHours: "When the air is worst",
    worstHoursHint: "Average PM2.5 by hour of day over the last 30 days (local time).",
    bestTime: "Best time for a walk",
    bestTimeHint: "The cleanest 2 hours in the next 24 hours (between 07:00 and 22:00), by forecast.",
    pm24: "PM2.5, 24 h",
    pm7: "PM2.5, 7 days",
    pm30: "PM2.5, 30 days",
    whoDays: "Days above WHO limit",
    of: (a: number, b: number) => `${a} of ${b}`,
    worstHour: "Worst hour this week: ",
    notFound: "City not found",
  },
  chart: {
    forecastArrow: "forecast →",
    forecast: "forecast",
    empty: "No data for the chart.",
    whoLine: "WHO daily limit 15 µg/m³",
    peak: (peak: string, low: string) => [
      `Pollution usually peaks around `,
      peak,
      ` and is lowest around `,
      low,
      `. In the heating season the evening peak is often caused by coal stoves and calm weather.`,
    ],
    avg: "avg",
    fewData: "Not enough data yet.",
    heatSummary: (worst: string, worstAqi: string, best: string, bestAqi: string) => [
      `The dirtiest day was `,
      worst,
      ` (average AQI ${worstAqi}), the cleanest was `,
      best,
      ` (AQI ${bestAqi}). Hover over a cell to see its value.`,
    ],
  },
  pollutants: {
    pm25: "fine dust, soot",
    pm10: "coarse dust",
    no2: "traffic, power plants",
    so2: "coal burning",
    o3: "ozone",
    co: "carbon monoxide",
    ratio: (r: string, who: string) => `${r}× the WHO guideline (${who})`,
  },
  ranking: {
    title: "Cities ranked by PM2.5",
    subtitle: (a: number, b: number) =>
      `Average fine dust concentration. In ${a} of ${b} cities it is above the WHO limit (15 µg/m³).`,
    periods: { "24h": "Day", "7d": "Week", "30d": "Month" },
    maxAqi: "max AQI",
    empty: "No data for this period yet.",
    whoNote: "The teal line is the WHO 2021 daily limit for PM2.5.",
    who: "WHO limit",
  },
  compare: {
    title: "Compare cities",
    subtitle: "PM2.5 for the last 7 days and the 4-day forecast.",
    button: "Compare",
    vs: "vs",
    now: "Now",
    cleaner: (city: string, pct: number) => `Over the week, the air in ${city} was ${pct}% cleaner on average.`,
    same: "Over the week, PM2.5 levels in these cities were about the same.",
    rows: {
      aqi: "AQI now",
      pm24: "PM2.5, 24 h",
      pm7: "PM2.5, 7 days",
      pm30: "PM2.5, 30 days",
      who: "Days above WHO (30 d)",
      worst: "Worst AQI this week",
    },
  },
  months: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
  weekdays: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
};

const DICTS: Record<Lang, Dict> = { ru, en };

export function t(lang: Lang): Dict {
  return DICTS[lang];
}

/** City name / region in the selected language. */
export function cityName(c: { name: string; nameEn: string }, lang: Lang) {
  return lang === "en" ? c.nameEn : c.name;
}
export function regionName(c: { region: string; regionEn: string }, lang: Lang) {
  return lang === "en" && c.regionEn ? c.regionEn : c.region;
}
