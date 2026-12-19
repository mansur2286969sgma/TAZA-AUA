import "server-only";

import type { Accuracy, CityCard, CityDetail, RankingItem, Status } from "./types";

const BASE = (process.env.BACKEND_API_URL ?? "http://localhost:8081/api").replace(/\/$/, "");

export class BackendError extends Error {
  constructor(
    message: string,
    public status?: number,
  ) {
    super(message);
  }
}

async function get<T>(path: string): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`${BASE}${path}`, { cache: "no-store", signal: AbortSignal.timeout(10_000) });
  } catch {
    throw new BackendError("Сервер данных недоступен. Запущен ли backend?");
  }
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    throw new BackendError(body.error ?? `Ошибка сервера (${response.status})`, response.status);
  }
  return response.json() as Promise<T>;
}

export const backendUrl = BASE;
export const getCities = () => get<CityCard[]>("/cities");
export const getCity = (slug: string) => get<CityDetail>(`/cities/${encodeURIComponent(slug)}`);
export const getRanking = (period: string) =>
  get<{ period: string; items: RankingItem[] }>(`/ranking?period=${encodeURIComponent(period)}`);
export const getStatus = () => get<Status>("/status");
export const getAccuracy = (slug: string, days = 30) =>
  get<Accuracy>(`/accuracy?city=${encodeURIComponent(slug)}&days=${days}`);
