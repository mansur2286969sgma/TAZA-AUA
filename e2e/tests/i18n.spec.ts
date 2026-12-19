import { expect, test } from "@playwright/test";

test("switching to English translates the UI, city names and AI answers", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "en", exact: true }).click();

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
