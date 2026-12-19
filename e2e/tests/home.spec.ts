import { expect, test } from "@playwright/test";

test.describe("home page", () => {
  test("shows all 18 cities on the map and in the list", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator(".aqi-pin")).toHaveCount(18);
    await expect(page.getByRole("listitem")).toHaveCount(18);
    await expect(page.getByText("Сейчас в Казахстане")).toBeVisible();
  });

  test("shows the AI digest", async ({ page }) => {
    await page.goto("/");
    const digest = page.locator("section", { hasText: "Сводка по Казахстану" });
    await expect(digest.getByText("ИИ · mock-model")).toBeVisible();
    await expect(digest).toContainText("Тестовый ответ ИИ");
    await expect(digest).not.toContainText("<think>");
  });

  test("search filters the list", async ({ page }) => {
    await page.goto("/");
    await page.getByPlaceholder("Найти город…").fill("петро");
    await expect(page.getByRole("listitem")).toHaveCount(1);
    await expect(page.getByRole("listitem")).toContainText("Петропавловск");
    await page.getByPlaceholder("Найти город…").fill("atlantis");
    await expect(page.getByText("Ничего не найдено")).toBeVisible();
  });

  test("opens a city page from the list", async ({ page }) => {
    await page.goto("/");
    await page.getByPlaceholder("Найти город…").fill("Темиртау");
    await page.getByRole("link", { name: "открыть" }).click();
    await expect(page).toHaveURL(/\/city\/temirtau$/);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Темиртау");
  });
});
