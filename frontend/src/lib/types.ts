export type LevelKey = "good" | "moderate" | "sensitive" | "unhealthy" | "very_unhealthy" | "hazardous";

export interface Category {
  key: LevelKey;
  label: string;
  color: string;
}

export interface City {
  slug: string;
  name: string;
  nameEn: string;
  region: string;
  regionEn: string;
  nameKk: string;
  regionKk: string;
  lat: number;
  lon: number;
  population: number;
}

export interface Snapshot {
  ts: string;
  aqi: number;
  category: Category;
  pm25: number | null;
  pm10: number | null;
  no2: number | null;
  so2: number | null;
  co: number | null;
  o3: number | null;
  temperature: number | null;
  windSpeed: number | null;
}

export interface CityCard extends City {
  current: Snapshot | null;
  change24h: number | null;
  pm25Avg24h: number | null;
}

export interface Point {
  ts: string;
  aqi: number | null;
  pm25: number | null;
  forecast: boolean;
  /** Taza Aua correction of the CAMS forecast (only when it measurably helps). */
  aqiAdjusted?: number;
}

export interface Window {
  from: string;
  to: string;
  avgAqi: number;
  avgPm25: number | null;
  category: Category;
}

export interface CityDetail {
  city: City;
  now: string;
  current: Snapshot | null;
  change24h: number | null;
  series: Point[];
  hourlyProfile: (number | null)[];
  heatmap: { date: string; hours: (number | null)[] }[];
  bestWindow: Window | null;
  tzOffsetHours: number;
  stats: {
    pm25Avg24h: number | null;
    pm25Avg7d: number | null;
    pm25Avg30d: number | null;
    whoDaysExceeded30d: number;
    daysWithData30d: number;
    worst7d: { ts: string; aqi: number; pm25: number | null } | null;
    next24hAqiMin: number | null;
    next24hAqiMax: number | null;
  };
}

export interface RankingItem {
  slug: string;
  name: string;
  nameEn: string;
  region: string;
  regionEn: string;
  nameKk: string;
  regionKk: string;
  avgPm25: number | null;
  avgAqi: number | null;
  maxAqi: number | null;
  category: Category | null;
  hours: number;
}

export interface LeadAccuracy {
  leadHours: number;
  samples: number;
  maePm25: number | null;
  maeAqi: number | null;
  biasAqi: number | null;
  categoryHit: number | null;
}

export interface Accuracy {
  city: string | null;
  days: number;
  leads: LeadAccuracy[];
  /** Same metrics for the corrected forecast, evaluated walk-forward. */
  adjusted: LeadAccuracy[];
  /** Relative change of the weighted AQI error (negative = correction is better). */
  improvement: number | null;
  correctionUsed: boolean;
}

export interface Status {
  version: string;
  uptimeSeconds: number;
  lastRun: {
    startedAt: string;
    finishedAt: string;
    okCities: number;
    failedCities: number;
    error: string | null;
  } | null;
  storedHours: number;
  ai: { enabled: boolean; model: string | null };
  telegram: { enabled: boolean; username: string | null };
  freshness: { latestObservation: string | null; ageMinutes: number | null; stale: boolean };
  source: string;
}

export type Profile = "general" | "child" | "sensitive" | "sport" | "elderly";

export interface Advice {
  text: string;
  source: "ai" | "rules";
  model?: string;
  note?: string;
  generatedAt: string;
}

export interface WeekStats {
  from: string;
  to: string;
  daysWithData: number;
  avgAqi: number | null;
  avgPm25: number | null;
  daysAboveWho: number;
  smogHours: number;
  worstDay: { date: string; avgAqi: number } | null;
  bestDay: { date: string; avgAqi: number } | null;
}

export interface WeeklyReport {
  city: string;
  report: { thisWeek: WeekStats; previousWeek: WeekStats; pm25ChangePct: number | null };
  summary: Advice;
}
