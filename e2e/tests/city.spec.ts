import { expect, test } from "@playwright/test";

test.describe("city page", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/city/karaganda");
  });

  test("renders charts, pollutants and the smog calendar", async ({ page }) => {
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Караганда");
    await expect(page.getByRole("img", { name: /AQI: последние 7 дней/ }).locator("rect")).not.toHaveCount(0);
    await expect(page.getByRole("heading", { name: "Что в воздухе сейчас" })).toBeVisible();
    await expect(page.getByText("PM2.5", { exact: true }).first()).toBeVisible();
    await expect(page.getByRole("heading", { name: "Календарь смога" })).toBeVisible();
    await expect(page.getByText("Лучшее время для прогулки")).toBeVisible();
    await expect(page.getByRole("heading", { name: "Насколько точен прогноз" })).toBeVisible();
  });

  test("AI advisor answers for a profile and a question", async ({ page }) => {
    const advisor = page.locator("section", { hasText: "ИИ-советник" });
    await expect(advisor.getByText("ИИ · mock-model")).toBeVisible();
    await expect(advisor).toContainText("Тестовый ответ ИИ");

    await advisor.getByRole("button", { name: /С ребёнком/ }).click();
    await expect(advisor).toContainText("Тестовый ответ ИИ");

    await advisor.getByPlaceholder("Спросите что-нибудь о воздухе…").fill("Можно гулять вечером?");
    await advisor.getByRole("button", { name: "Спросить" }).click();
    await expect(advisor).toContainText("Вопрос: Можно гулять вечером?");
  });

  test("CSV export returns hourly rows", async ({ request }) => {
    const res = await request.get("/api/backend/cities/karaganda/export.csv?days=2");
    expect(res.ok()).toBeTruthy();
    expect(res.headers()["content-type"]).toContain("text/csv");
    expect(res.headers()["content-disposition"]).toContain("taza-aua-karaganda-2d.csv");
    const lines = (await res.text()).trim().split("\n");
    expect(lines[0]).toBe("ts_utc,local_time,pm2_5,pm10,no2,so2,co,o3,us_aqi,temperature_c,wind_kmh");
    expect(lines.length).toBeGreaterThan(40);
  });
});

test("unknown city returns 404", async ({ page }) => {
  const response = await page.goto("/city/atlantis");
  expect(response?.status()).toBe(404);
  await expect(page.getByText("Страница не найдена")).toBeVisible();
});

test("Telegram card links to the bot with a deep link for the city", async ({ page }) => {
  await page.goto("/city/temirtau");
  const link = page.getByRole("link", { name: "Подписаться в Telegram" });
  await expect(link).toHaveAttribute("href", "https://t.me/TazaAuaTestBot?start=temirtau");
});

test("API documentation is reachable through the site", async ({ page, request }) => {
  const spec = await (await request.get("/api/backend/openapi.json")).json();
  expect(spec.openapi).toBe("3.1.0");
  expect(Object.keys(spec.paths)).toContain("/cities/{slug}");
  await page.goto("/");
  await expect(page.getByRole("link", { name: "API", exact: true })).toHaveAttribute("href", "/api/backend/docs");
  const docs = await request.get("/api/backend/docs");
  expect(docs.headers()["content-type"]).toContain("text/html");
});

test("weekly summary block shows two-week comparison and AI text", async ({ page }) => {
  await page.goto("/city/temirtau");
  const weekly = page.locator("section", { hasText: "Итоги недели" });
  await expect(weekly.getByText("Средний AQI")).toBeVisible();
  await expect(weekly.getByText("ИИ · mock-model")).toBeVisible();
  await expect(weekly).toContainText("Тестовый ответ ИИ");
});

test("status page reports a healthy system; metrics are not exposed publicly", async ({ page, request }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Статус" }).click();
  await expect(page).toHaveURL(/\/status$/);
  await expect(page.getByRole("status")).toContainText("Всё работает");
  await expect(page.getByText("mock-model")).toBeVisible();
  await expect(page.getByText("@TazaAuaTestBot")).toBeVisible();
  expect((await request.get("/api/backend/metrics")).status()).toBe(404);
});
