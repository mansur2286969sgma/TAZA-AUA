import { expect, test, type Page } from "@playwright/test";

// Mobile Chrome widens the *layout* viewport when content is too wide (window.innerWidth grows),
// so comparisons against innerWidth always pass. Compare with the real device width instead.
async function overflowPx(page: Page): Promise<number> {
  const device = page.viewportSize()!.width;
  return page.evaluate((width) => document.documentElement.scrollWidth - width, device);
}

for (const path of ["/", "/city/karaganda", "/ranking", "/compare", "/about", "/status"]) {
  test(`no horizontal overflow on ${path}`, async ({ page }) => {
    await page.goto(path);
    await page.waitForLoadState("networkidle");
    expect(await overflowPx(page)).toBeLessThanOrEqual(1);
  });
}

// Longer Kazakh and English labels must not push navigation or the language switch off screen.
// 360 px is the most common narrow Android width.
test.describe("narrow phone", () => {
  test.use({ viewport: { width: 360, height: 780 } });

  for (const lang of ["ru", "kk", "en"]) {
    test(`header fits on a phone (${lang})`, async ({ page, context, baseURL }) => {
      await context.addCookies([{ name: "lang", value: lang, url: baseURL! }]);
      for (const path of ["/", "/city/karaganda", "/compare"]) {
        await page.goto(path);
        await page.waitForLoadState("networkidle");
        expect(await overflowPx(page), `${lang} ${path}`).toBeLessThanOrEqual(1);
        // The language switch must be reachable without scrolling sideways.
        const rights = await page
          .locator("header button")
          .evaluateAll((els) => els.map((e) => e.getBoundingClientRect().right));
        for (const right of rights) expect(right, `${lang} ${path}`).toBeLessThanOrEqual(360);
      }
    });
  }
});
