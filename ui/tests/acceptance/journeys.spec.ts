import { cp } from "node:fs/promises";
import path from "node:path";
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
  await expect(panel.getByText("Show a book that does not exist", { exact: true })).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

for (const colorScheme of ["light", "dark"] as const) {
  test(`a command-line transcript keeps the dark terminal with readable output and errors in ${colorScheme}`, async ({
    page,
    served,
  }) => {
    await page.emulateMedia({ colorScheme });
    await page.setViewportSize({ width: 1280, height: 900 });
    const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
    await page.goto(served.opener);
    await model;
    await page.evaluate(() => {
      window.location.hash = "#/journeys?selected=%2Fjourneys%2Fshelf%2Fa-missing-book-is-named.md";
    });

    const panel = page.getByRole("complementary", { name: "Selected journey" });
    const transcript = panel.getByRole("list", { name: "Transcript" });
    const terminal = transcript.locator("pre").first();
    await expect(terminal).toHaveCSS("background-color", "rgb(29, 35, 43)");
    await expect(terminal).toHaveCSS("color", "rgb(223, 228, 234)");
    const error = transcript.getByText(/shelf::books::not_found/);
    await error.scrollIntoViewIfNeeded();
    await expect(error).toBeVisible();
    await expectNoAccessibilityViolations(page);
  });
}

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

/** Copies the fixtures' journey run folders into the served data directory. */
async function runFolders(data: string) {
  await cp(path.join(fixtures, "data/journeys"), path.join(data, "journeys"), { recursive: true });
}

const fixtures = path.resolve(import.meta.dirname, "../../../tests/fixtures");

const webRun =
  "#/journeys/run?journey=%2Fjourneys%2Freading%2Fopen-todays-reading.md&evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2F20261221T2200Z-0b9c%2Fopen-todays-reading%2Fsteps";

for (const width of [1280, 800, 390]) {
  test(`a web run's page fits a ${width} px window, with each passing step's picture from this Mac`, async ({
    page,
    served,
  }) => {
    await runFolders(served.data);
    await page.setViewportSize({ width, height: 900 });
    const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
    await page.goto(served.opener);
    await model;
    await page.evaluate((hash) => {
      window.location.hash = hash;
    }, webRun);

    await expect(page.getByText(/come from this Mac's run folder/)).toBeVisible();
    const big = page.getByRole("region", { name: "Step 1" });
    await expect(
      big.getByRole("img", { name: "Step 1, Open the page, after the step" }),
    ).toBeVisible();
    await page.getByRole("button", { name: /3\. Go back to today's list/ }).click();
    await expect(
      page.getByRole("region", { name: "Step 3" }).getByRole("img", {
        name: "No screenshot: this step has no shot: line.",
      }),
    ).toBeVisible();
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
    await expectNoAccessibilityViolations(page);
  });
}

test("at actual size the large screenshot scrolls in a box that the keyboard reaches and scrolls", async ({
  page,
  served,
}) => {
  await runFolders(served.data);
  await page.setViewportSize({ width: 1280, height: 900 });
  const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
  await page.goto(served.opener);
  await model;
  await page.evaluate((hash) => {
    window.location.hash = hash;
  }, webRun);
  const big = page.getByRole("region", { name: "Step 1" });
  await expect(
    big.getByRole("img", { name: "Step 1, Open the page, after the step" }),
  ).toBeVisible();

  const sizeButton = big.getByRole("button", { name: "Actual size" });
  await sizeButton.click();
  await expectNoAccessibilityViolations(page);

  // The box comes next after the switch in the keyboard's order.
  await page.keyboard.press("Tab");
  const box = page.getByRole("region", { name: "Step 1 at actual size" });
  await expect(box).toBeFocused();
  const scrolls = await box.evaluate((element) => element.scrollWidth > element.clientWidth);
  expect(scrolls).toBe(true);
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => box.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
});

test("a failed web run shows the board's picture of the failed step and says why the passing one is empty", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
  await page.goto(served.opener);
  await model;
  await page.evaluate(() => {
    window.location.hash = "#/journeys?selected=%2Fjourneys%2Freading%2Fmark-an-entry-read.md";
  });

  const panel = page.getByRole("complementary", { name: "Selected journey" });
  await panel.getByRole("link", { name: "Open the run" }).click();

  // The page opens on the failed step, as the signed-off mockup does.
  await expect(
    page.getByRole("region", { name: "Step 2" }).getByRole("img", { name: /^Step 2/ }),
  ).toBeVisible();
  await page.getByRole("button", { name: /1\. Open the page/ }).click();
  await expect(
    page.getByRole("region", { name: "Step 1" }).getByRole("img", {
      name: /^No screenshot on this Mac/,
    }),
  ).toBeVisible();
  await expect(page.getByText(/come from this Mac's run folder/)).toHaveCount(0);
});

for (const width of [1280, 800, 390]) {
  test(`a command-line run's transcript fits a ${width} px window and its long output scrolls`, async ({
    page,
    served,
  }) => {
    await page.setViewportSize({ width, height: 900 });
    const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
    await page.goto(served.opener);
    await model;
    await page.evaluate(() => {
      window.location.hash = "#/journeys?selected=%2Fjourneys%2Fshelf%2Fread-a-books-details.md";
    });

    const transcript = page.getByRole("list", { name: "Transcript" });
    await expect(transcript.getByText("3. Show the book")).toBeVisible();
    await expect(transcript.getByRole("button", { name: "Show 3 more lines" })).toBeVisible();
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
    await expectNoAccessibilityViolations(page);
  });
}
