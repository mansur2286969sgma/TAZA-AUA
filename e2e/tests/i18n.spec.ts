import { expect, test } from "@playwright/test";

test("switching to English translates the UI, city names and AI answers", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "EN", exact: true }).click();

  await expect(page.getByRole("link", { name: "Map", exact: true })).toBeVisible();
  await expect(page.getByText("Kazakhstan right now")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");

  await page.goto("/city/karaganda");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Karaganda");
  const advisor = page.locator("section", { hasText: "AI advisor" });
  await expect(advisor).toContainText("Mock AI advice");

  // The choice is remembered across navigations.
  await page.goto("/ranking");
  await expect(page.getByRole("heading", { name: "Cities ranked by PM2.5" })).toBeVisible();

  const body = await page.locator("main").innerText();
  expect(body).not.toMatch(/[А-Яа-яЁё]{3,}/);
});

test("Kazakh: interface, official city names and AI answers", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "ҚАЗ", exact: true }).click();

  await expect(page.getByRole("link", { name: "Салыстыру", exact: true })).toBeVisible();
  await expect(page.getByText("Қазақстанда қазір")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "kk");

  await page.goto("/city/oskemen");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Өскемен");
  await expect(page.getByText("Шығыс Қазақстан облысы")).toBeVisible();
  const advisor = page.locator("section", { hasText: "ЖИ-кеңесші" });
  await expect(advisor).toContainText("ЖИ жауабы");

  const digest = await page.request.get("/api/backend/digest?lang=kk");
  expect((await digest.json()).text).toContain("ЖИ жауабы");
});
