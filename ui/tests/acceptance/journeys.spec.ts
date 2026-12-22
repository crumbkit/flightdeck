import { expect } from "@playwright/test";
import journeys from "../fixtures/journeys.json" with { type: "json" };
import { expectNoAccessibilityViolations } from "./checks";
import { test } from "./real";

// The page's address holds the launch code until the page removes it, so
// no trace is kept of these tests. Flightdeck holds shelf, so the tree of
// shelf's journeys names shelf's commands with no journey.
test.use({ trace: "off", tool: "shelf" });

test("the Journeys page draws the plugin's tree and the selected journey's last run", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
  await page.goto(served.opener);
  await model;
  const tree = page.waitForResponse((response) => response.url().endsWith("/api/journeys"));
  await page.evaluate(() => {
    window.location.hash = "#/journeys";
  });
  expect(await (await tree).json()).toEqual(journeys);
  const views = page.getByRole("navigation", { name: "Views" });
  await expect(views.getByRole("link", { name: "Journeys" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  const nav = page.getByRole("navigation", { name: "Journeys" });
  await expect(nav.getByText("books summarize")).toBeVisible();
  await expectNoAccessibilityViolations(page);

  await nav.getByRole("link", { name: /asks for a book that is not there/ }).click();

  const panel = page.getByRole("complementary", { name: "Selected journey" });
  await expect(panel.getByText("Failed at step 4; the product was at fault")).toBeVisible();
  await expect(panel.getByText("$ shelf books list --json", { exact: true })).toBeVisible();
  await expect(panel.getByText("Show a book that does not exist")).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

for (const colorScheme of ["light", "dark"] as const) {
  test(`the Journeys page fits a phone in ${colorScheme} and keeps the rail behind Views`, async ({
    page,
    served,
  }) => {
    await page.emulateMedia({ colorScheme });
    await page.setViewportSize({ width: 390, height: 844 });
    const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
    await page.goto(served.opener);
    await model;
    await page.evaluate(() => {
      window.location.hash = "#/journeys?selected=%2Fjourneys%2Freading%2Fmark-an-entry-read.md";
    });

    const panel = page.getByRole("complementary", { name: "Selected journey" });
    await expect(panel.getByText("Failed at step 2; the journey was at fault")).toBeVisible();
    await expect(page.getByRole("button", { name: "Views" })).toBeVisible();
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
    await expectNoAccessibilityViolations(page);
  });
}
