import { expect, test } from "@playwright/test";

const PAGES = ["/", "/city/karaganda", "/ranking", "/compare", "/about", "/status", "/api/backend/docs"];

test("Content-Security-Policy is sent and nothing on the site violates it", async ({ page }) => {
  // Record violations reported by the browser itself.
  await page.addInitScript(() => {
    (window as unknown as { __csp: string[] }).__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => {
      (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI}`);
    });
  });
  for (const path of PAGES) {
    const response = await page.goto(path);
    const csp = response!.headers()["content-security-policy"];
    expect(csp, path).toContain("default-src 'self'");
    expect(csp, path).toContain("frame-ancestors 'none'");
    await page.waitForLoadState("networkidle");
    // Interact a bit: the AI advisor and the map popups run client-side code.
    if (path === "/city/karaganda") await page.getByRole("button", { name: /С ребёнком/ }).click();
    if (path === "/") await page.locator(".aqi-pin").first().click();
    await page.waitForTimeout(300);
    const violations = await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp);
    expect(violations, path).toEqual([]);
  }
});

test("security headers and no framework fingerprint", async ({ request }) => {
  const res = await request.get("/");
  const h = res.headers();
  expect(h["x-content-type-options"]).toBe("nosniff");
  expect(h["x-frame-options"]).toBe("DENY");
  expect(h["referrer-policy"]).toBe("strict-origin-when-cross-origin");
  expect(h["x-powered-by"]).toBeUndefined();
});
