import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Page, type Request } from "@playwright/test";

/**
 * Playwright's test, which fails any test whose page logs an error,
 * including a Content-Security-Policy violation (APP-7).
 */
export const test = base.extend<{ errors: string[] }>({
  errors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("console", (message) => {
        if (message.type() === "error") {
          errors.push(message.text());
        }
      });
      await use(errors);
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

/**
 * Counts the page's requests from now on, and returns a wait that ends
 * when none is in flight and none starts across two frames. A test that
 * calls the wait before it ends lets the page finish its fetches, so
 * stopping the server cannot cut one off and make the page log an error.
 */
export function watchRequests(page: Page): () => Promise<void> {
  const open = new Set<Request>();
  page.on("request", (request) => open.add(request));
  page.on("requestfinished", (request) => open.delete(request));
  page.on("requestfailed", (request) => open.delete(request));
  return async () => {
    do {
      await expect.poll(() => open.size, { message: "requests still in flight" }).toBe(0);
      // A reply can lead the page to fetch again once it draws, so the
      // wait looks again after two frames.
      await page.evaluate(
        // biome-ignore lint/style/noRestrictedGlobals: the test waits for the page's frames in the browser (BASE-7)
        () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
      );
    } while (open.size > 0);
  };
}

/** Checks the page with axe against WCAG 2.0, 2.1 and 2.2 A and AA (APP-8). */
export async function expectNoAccessibilityViolations(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
}
