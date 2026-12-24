import { expect, type Page } from "@playwright/test";
import { expectNoAccessibilityViolations, watchRequests } from "./checks";
import { test } from "./real";

// The Journeys page's board picker, filter and Steps bar, in each state of
// the signed-off mockup. Every board is a folder under the test's home,
// and the fake board reads each one alike. The page's address holds the
// launch code until the page removes it, so no trace is kept.

/** A board's name of 64 characters, which must wrap on a phone. */
const long = "a-board-whose-folder-name-runs-on-to-sixty-four-characters-in-al";

test.use({
  trace: "off",
  tool: "shelf",
  knownBoards: {
    boards: [
      { name: "harbour" },
      { name: "notes-archive", kind: "missing" },
      { name: "empty-board", kind: "empty" },
      { name: long },
    ],
  },
});

/** Signs the page in and opens the Journeys page at `query`. */
async function open(page: Page, opener: string, query = "") {
  const model = page.waitForResponse((response) => response.url().endsWith("/api/model"));
  await page.goto(opener);
  await model;
  await page.evaluate(
    (hash) => {
      window.location.hash = hash;
    },
    `#/journeys${query === "" ? "" : `?${query}`}`,
  );
}

/** Returns whether the page scrolls sideways. */
async function wide(page: Page): Promise<boolean> {
  return page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
}

test("the board picker lists every known board and shows the picked board's journeys", async ({
  page,
  served,
}) => {
  expect(long).toHaveLength(64);
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener);

  const button = page.getByRole("button", { name: /^Board personal/ });
  await expect(page.getByRole("navigation", { name: "Journeys" })).toBeVisible();
  await expectNoAccessibilityViolations(page);
  await button.focus();
  await page.keyboard.press("Enter");
  const list = page.getByRole("group", { name: "Boards in ~/.config/board/config.json" });
  await expect(list.getByRole("radio")).toHaveCount(5);
  await expect(list.getByRole("radio", { name: /^personal/ })).toBeFocused();
  await expectNoAccessibilityViolations(page);

  await page.keyboard.press("ArrowDown");
  await expect(page).toHaveURL(/#\/journeys\?board=harbour$/);
  await page.keyboard.press("Enter");
  await expect(list).toBeHidden();
  await expect(page.getByRole("button", { name: /^Board harbour/ })).toBeFocused();
  await expect(page.getByRole("navigation", { name: "Journeys" })).toBeVisible();

  await page.reload();
  await expect(page.getByRole("button", { name: /^Board harbour/ })).toBeVisible();
});

test("the filter and the Failed or not run button narrow the tree and survive a reload", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener, "board=harbour");
  const tree = page.getByRole("navigation", { name: "Journeys" });

  await page.getByRole("searchbox", { name: /Filter journeys/ }).fill("details");
  await expect(page.getByRole("status").filter({ hasText: "journeys" })).toHaveText(
    "1 of 7 journeys",
  );
  await expect(tree.locator("mark")).toHaveText("details");
  await expectNoAccessibilityViolations(page);

  await page.getByRole("button", { name: "Failed or not run" }).click();
  await expect(
    tree.getByText(
      "No journey on this board matches “details” among those that failed or have not run.",
    ),
  ).toBeVisible();
  await expectNoAccessibilityViolations(page);
  await expect(page).toHaveURL(/board=harbour&q=details&only=failed-or-not-run/);

  await page.reload();
  await expect(page.getByRole("searchbox", { name: /Filter journeys/ })).toHaveValue("details");
  await expect(page.getByRole("button", { name: "Failed or not run" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await tree.getByRole("button", { name: "Clear the filter and show every journey" }).click();
  await page.getByRole("button", { name: "Failed or not run" }).click();
  await expect(page.getByRole("status").filter({ hasText: "journeys" })).toHaveText(
    "5 of 7 journeys",
  );
  await expectNoAccessibilityViolations(page);
});

test("a step that the run never reached keeps its contrast", async ({ page, served }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(
    page,
    served.opener,
    "selected=%2Fjourneys%2Fshelf%2Fremove-a-book-and-see-it-gone.md",
  );

  const panel = page.getByRole("complementary", { name: "Selected journey" });
  await expect(panel.locator("li.unrun")).toHaveText(/List the books/);
  await expectNoAccessibilityViolations(page);
});

test("the Steps bar has one marker for each step of the last run and names their count", async ({
  page,
  served,
}) => {
  const quiet = watchRequests(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener, "selected=%2Fjourneys%2Freading%2Fmark-an-entry-read.md");

  const panel = page.getByRole("complementary", { name: "Selected journey" });
  const bar = panel.getByRole("list", { name: "Steps, 1 of 2 passed, failed at step 2" });
  await expect(bar.getByRole("listitem")).toHaveCount(2);
  await expectNoAccessibilityViolations(page);

  await page.evaluate(() => {
    window.location.hash = "#/journeys?selected=%2Fjourneys%2Fshelf%2Fread-a-books-details.md";
  });
  await expect(panel.getByRole("list", { name: "Steps, 3 of 3 passed" })).toBeVisible();
  // The bar can show before the page has read the journey's records, and
  // the server stops when the test ends.
  await quiet();
});

test("a board whose folder is missing says so and offers the other boards", async ({
  page,
  served,
  errors,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener, "board=notes-archive");

  const alert = page.getByRole("alert");
  await expect(alert).toContainText("Flightdeck cannot read the notes-archive board.");
  await expect(alert).toContainText("Attach the drive that holds it, or pick another board.");
  await expect(page.getByRole("button", { name: /^Board notes-archive/ })).toBeVisible();
  await expectNoAccessibilityViolations(page);
  // Chrome logs the server's 404 for the missing folder as an error. It is
  // the one error this test expects, so the check of the page's errors
  // leaves it out.
  const missing = errors.findIndex((error) => error.includes("status of 404"));
  expect(missing).toBeGreaterThanOrEqual(0);
  errors.splice(missing, 1);
});

test("a board with no journeys says so", async ({ page, served }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener, "board=empty-board");

  await expect(
    page.getByText("The empty-board board has no journeys.", { exact: false }),
  ).toBeVisible();
  await expect(page.getByRole("toolbar", { name: "Tree controls" })).toHaveCount(0);
  await expectNoAccessibilityViolations(page);
});

test("a long board name wraps on a phone, in the button and in the list, without scrolling sideways", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, served.opener, `board=${long}`);

  const button = page.getByRole("button", { name: new RegExp(`^Board ${long}`) });
  await expect(button).toBeVisible();
  expect(await wide(page)).toBe(false);
  await button.click();
  await expect(page.getByRole("radio", { name: new RegExp(long) })).toBeFocused();
  expect(await wide(page)).toBe(false);
  await expectNoAccessibilityViolations(page);
});

test("a journey's whole title shows at desktop width, wrapped rather than cut off", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, served.opener);

  const title = "A reader who asks for a book that is not there is told which id was missing";
  const label = page
    .getByRole("navigation", { name: "Journeys" })
    .getByRole("link", { name: new RegExp(title) })
    .locator(".jr-lbl");
  await expect(label).toHaveText(title);
  const clipped = await label.evaluate((element) => element.scrollWidth > element.clientWidth);
  expect(clipped).toBe(false);
});

test.describe("with only the board flightdeck started on", () => {
  test.use({ knownBoards: { boards: [] } });

  test("the page names the board and offers no picker", async ({ page, served }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await open(page, served.opener);

    await expect(page.getByText("the only board in ~/.config/board/config.json")).toBeVisible();
    await expect(page.getByRole("button", { name: /^Board/ })).toHaveCount(0);
    await expectNoAccessibilityViolations(page);
  });
});
