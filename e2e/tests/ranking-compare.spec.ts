import { expect, test } from "@playwright/test";

test("ranking lists all cities and switches period", async ({ page }) => {
  await page.goto("/ranking");
  const rows = page.locator("main a[href^='/city/']");
  await expect(rows).toHaveCount(18);
  await page.getByRole("link", { name: "Месяц" }).click();
  await expect(page).toHaveURL(/period=30d/);
  await expect(rows).toHaveCount(18);
});

test("compare page shows two cities and accepts a new pair", async ({ page }) => {
  await page.goto("/compare?a=temirtau&b=atyrau");
  await expect(page.getByRole("heading", { name: "Сравнение городов" })).toBeVisible();
  await expect(page.locator("table")).toContainText("Темиртау");
  await expect(page.locator("table")).toContainText("Атырау");

  await page.locator("select[name=b]").selectOption("almaty");
  await page.getByRole("button", { name: "Сравнить" }).click();
  await expect(page).toHaveURL(/a=temirtau&b=almaty/);
  await expect(page.locator("table")).toContainText("Алматы");
});
