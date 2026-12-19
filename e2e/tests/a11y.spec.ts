import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const PAGES = ["/", "/city/karaganda", "/ranking", "/compare", "/about", "/status"];

for (const lang of ["ru", "kk", "en"]) {
  for (const path of PAGES) {
    test(`a11y (WCAG 2.1 AA): ${path} [${lang}]`, async ({ page, context, baseURL }) => {
      await context.addCookies([{ name: "lang", value: lang, url: baseURL! }]);
      await page.goto(path);
      await page.waitForLoadState("networkidle");
      const results = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
        // Third-party map tiles and their attribution are outside our control.
        .exclude(".leaflet-tile-pane")
        .analyze();
      const summary = results.violations.map(
        (v) => `${v.id} (${v.impact}): ${v.nodes.length}× — ${v.nodes[0]?.target.join(" ")}`,
      );
      expect(summary, summary.join("\n")).toEqual([]);
    });
  }
}
