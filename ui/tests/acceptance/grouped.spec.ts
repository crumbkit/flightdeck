// The Compliance page's grouped matrix and live controls in a real browser,
// against signed artboards 66 to 71 and 73 to 77: the page the build writes,
// opened from disk with the grouped crumbkit sample inside it.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import {
  degradedSampleJson,
  GROUPED_SET,
  groupedSampleJson,
  newestCommitSampleJson,
  OTHERS,
  panelSampleJson,
  reviewsSampleJson,
} from "../fixtures/compliance/grouped";
import { expectNoAccessibilityViolations, test } from "./checks";
import { artboards, differingShare, MOST_DIFFERING, pageWith } from "./pages";

const grouped = pageWith(groupedSampleJson());

const degraded = pageWith(degradedSampleJson());

const reviews = pageWith(reviewsSampleJson());

const newestCommit = pageWith(newestCommitSampleJson());

const panelSample = pageWith(panelSampleJson());

/** The stored view's key for the grouped sample's imposed set. */
const VIEW_KEY = `flightdeck.compliance.view.${GROUPED_SET}`;

/** The nine repositories artboard 66 leaves off the page, by their full names. */
const OFF = OTHERS.map((name) => `crumbkit/${name}`);

/**
 * Opens the grouped sample at `hash` with `removed` and `hidden` stored as
 * the reader's view, as a reader who chose them on an earlier visit would.
 */
async function openGrouped(
  page: Page,
  {
    removed = OFF,
    hidden = [],
    hash = "#/",
    path = grouped,
  }: {
    removed?: readonly string[];
    hidden?: readonly string[];
    hash?: string;
    path?: string;
  } = {},
) {
  await page.addInitScript(
    ([key, value]) => {
      if (window.localStorage.getItem(key) === null) window.localStorage.setItem(key, value);
    },
    [VIEW_KEY, JSON.stringify({ v: 1, removed, hidden })] as const,
  );
  await page.goto(`${pathToFileURL(path).href}${hash}`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}

/** The matrix card. */
function matrix(page: Page) {
  return page.getByRole("region", { name: /by repository/i });
}

/** The short names in the matrix's column headers. */
async function columnNames(page: Page): Promise<string[]> {
  return matrix(page).locator("thead th.cs-r a").allInnerTexts();
}

/** jumpgate's column head, which a retrying assertion waits for. */
function jumpgateHead(page: Page) {
  return matrix(page).locator("thead th.cs-r a", { hasText: /^jumpgate$/ });
}

/** Whether the page has stored a view that no longer takes `name` off it. */
async function storedShows(page: Page, name: string): Promise<boolean> {
  return page.evaluate(
    ([key, quoted]) => {
      const text = window.localStorage.getItem(key);
      return text !== null && !text.includes(quoted);
    },
    [VIEW_KEY, JSON.stringify(name)] as const,
  );
}

/** Points at a column's header, which shows its remove button, and opens the menu. */
async function openColumnMenu(page: Page, name: string) {
  await matrix(page)
    .locator("th.cs-r")
    .filter({ hasText: name.split("/")[1] ?? name })
    .hover();
  await matrix(page)
    .getByRole("button", { name: `Options for ${name}` })
    .click();
}

/** One part compared: the artboard's selector, then the page's. */
type Part = readonly [string, string];

/**
 * Screenshots `parts` of artboard `file` at `width`, then the same parts of
 * the page after `open` draws it, and checks they differ by less than
 * MOST_DIFFERING and by less than half what the unstyled page differs.
 */
async function matchesArtboard(
  page: Page,
  file: string,
  width: number,
  parts: readonly Part[],
  open: () => Promise<void>,
  pageWidth = width,
) {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width, height: 900 });
  await page.setContent(readFileSync(join(artboards, `${file}.html.txt`), "utf8"));
  const drawn: Buffer[] = [];
  for (const [selector] of parts) drawn.push(await page.locator(selector).first().screenshot());
  // A page as wide as the artboard's main column draws its table as wide.
  await page.setViewportSize({ width: pageWidth, height: 900 });
  await open();
  const mean = async () => {
    let sum = 0;
    for (const [at, [, selector]] of parts.entries()) {
      const artboard = drawn[at];
      if (artboard === undefined) throw new Error(`no artboard part ${at}`);
      sum += await differingShare(
        page,
        artboard,
        await page.locator(selector).first().screenshot(),
      );
    }
    return sum / parts.length;
  };
  const share = await mean();
  await page.evaluate(() => {
    for (const style of document.querySelectorAll("style")) style.remove();
  });
  const control = await mean();
  test.info().annotations.push({
    type: "differing share",
    description: `${file}: ${share.toFixed(3)} against ${control.toFixed(3)} unstyled`,
  });
  expect(share).toBeLessThan(MOST_DIFFERING);
  expect(share).toBeLessThan(control / 2);
}

/** What artboards 69 and 73 take off the page, leaving crumbkit/deadband and crumbkit/flare. */
const TWO_OFF = [
  ...OFF,
  ...["board", "flightdeck", "crumbkit", "multiverse", "starmap"].map((name) => `crumbkit/${name}`),
];

/**
 * The viewport at which the page's matrix is as wide as the matrix of an
 * artboard drawn at 1,360 px, whose main column stops at 1,280 px.
 */
const ARTBOARD_PAGE = 1288;

/** The page's matrix card. */
const MATRIX_CARD = "section[aria-labelledby=matrix-heading]";

test("the grouped matrix draws one row per group with each repository's value, as artboard 66 does", async ({
  page,
}) => {
  await matchesArtboard(
    page,
    "grouped-matrix",
    1360,
    [
      ["table thead", `${MATRIX_CARD} thead`],
      [
        'tr:has-text("Documentation budgets")',
        `${MATRIX_CARD} tr:has-text("Documentation budgets")`,
      ],
      ['tr:has-text("Rust code")', `${MATRIX_CARD} tr:has-text("Rust code")`],
    ],
    () => openGrouped(page),
    ARTBOARD_PAGE,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await columnNames(page)).toEqual([
    "board",
    "flightdeck",
    "crumbkit",
    "deadband",
    "multiverse",
    "starmap",
    "flare",
  ]);
  await expect(matrix(page).locator(".cs-org")).toHaveText(["crumbkit"]);
  const toolchains = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Toolchains/ });
  await expect(toolchains.locator(".cs-ids")).toHaveText(/^7 rules · /);
  await expect(toolchains).toContainText("rust 1.100.0");
  const budgets = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Documentation budgets/ });
  await expect(budgets.locator(".cs-bad").last()).toHaveText("256 / 200");
  await expect(matrix(page)).toContainText("Written rules, one row per group");
  await expect(
    matrix(page)
      .locator("tr")
      .filter({ hasText: /^Publication boundaries/ }),
  ).toContainText("6 written");
});

test("Add repository lists the config's repositories that are not on the page and adds one, as artboard 67 does", async ({
  page,
}) => {
  await matchesArtboard(page, "add-repository", 1360, [[".fd > .pop", ".cs-pop"]], async () => {
    await openGrouped(page);
    await page.getByRole("button", { name: "+ Add repository" }).click();
    await page.getByLabel("Repository, as owner/name").fill("jumpgate");
  });
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.getByRole("button", { name: "+ Add repository" }).click();
  const dialog = page.getByRole("dialog", { name: "Add a repository" });
  await dialog.getByLabel("Repository, as owner/name").fill("jumpgate");
  await expect(dialog).toContainText("8 more repositories in this config are not on the page");
  await expect(dialog).toContainText("Kept for your next visit.");
  await dialog.getByRole("button", { name: "Add crumbkit/jumpgate" }).click();
  await expect(dialog).toBeHidden();
  await expect(jumpgateHead(page)).toHaveCount(1);
  await expect(matrix(page).locator("th.cs-added")).toHaveCount(1);
  // The page keeps the addition in the browser for the next visit as well
  // as in its address.
  await expect.poll(() => storedShows(page, "crumbkit/jumpgate")).toBe(true);
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(jumpgateHead(page)).toHaveCount(1);
  await page.keyboard.press("Escape");
});

test("a reload keeps an added repository from the page's address when the browser has lost its stored view", async ({
  page,
}) => {
  await openGrouped(page);
  await page.getByRole("button", { name: "+ Add repository" }).click();
  const dialog = page.getByRole("dialog", { name: "Add a repository" });
  await dialog.getByLabel("Repository, as owner/name").fill("jumpgate");
  await dialog.getByRole("button", { name: "Add crumbkit/jumpgate" }).click();
  await expect(jumpgateHead(page)).toHaveCount(1);
  await expect(page).toHaveURL(/#\/\?removed=/);
  expect(new URL(page.url()).hash).not.toContain("jumpgate");
  // Chromium on Linux can drop a page's local storage across a reload when
  // the page is opened from disk; the test drops it on purpose, and the
  // init script then seeds the nine-repository view again.
  await page.evaluate(() => window.localStorage.clear());
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(jumpgateHead(page)).toHaveCount(1);
  expect(await columnNames(page)).toHaveLength(8);
});

test("a link whose view is malformed shows the stored view", async ({ page }) => {
  await openGrouped(page, { hash: "#/?removed=%E0%A4%A&hidden=bogus" });
  expect(await columnNames(page)).toHaveLength(7);
  await expect(matrix(page)).not.toContainText("are hidden");
});

test("a link that names a view shows it in place of the stored view", async ({ page }) => {
  await openGrouped(page, { hash: "#/?removed=crumbkit%2Fjumpgate&hidden=suites" });
  expect(await columnNames(page)).toHaveLength(15);
  expect(await columnNames(page)).not.toContain("jumpgate");
  await expect(matrix(page)).toContainText(/Suites are hidden/);
});

test("Add repository closes on Escape and adds nothing", async ({ page }) => {
  await openGrouped(page);
  await page.getByRole("button", { name: "+ Add repository" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Add a repository" })).toBeHidden();
  expect(await columnNames(page)).toHaveLength(7);
});

test("an added column's toast offers Undo, and a column's menu removes it for the next visit, as artboard 68 does", async ({
  page,
}) => {
  // Artboard 68 draws the page just after the reader added crumbkit/jumpgate.
  await matchesArtboard(
    page,
    "remove-repository",
    1360,
    [
      [".toast", ".cs-toast"],
      ["table thead", `${MATRIX_CARD} thead`],
      [
        'tr:has-text("Rules measured on each check")',
        `${MATRIX_CARD} tr:has-text("Rules measured on each check")`,
      ],
    ],
    async () => {
      await openGrouped(page, { removed: OFF });
      await page.getByRole("button", { name: "+ Add repository" }).click();
      await page.getByLabel("Repository, as owner/name").fill("jumpgate");
      await page.getByRole("button", { name: "Add crumbkit/jumpgate" }).click();
      await expect(page.locator(".cs-toast")).toContainText("crumbkit/jumpgate");
      // The artboard draws the pointer over jumpgate's header, which shows its remove button.
      await matrix(page).locator("th.cs-added").hover();
    },
    ARTBOARD_PAGE,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await openColumnMenu(page, "crumbkit/jumpgate");
  await expect(matrix(page).getByRole("menu")).toContainText("crumbkit/jumpgate");
  await expect(matrix(page).getByRole("menuitem", { name: "Open its page" })).toHaveAttribute(
    "href",
    /#\/repositories\/crumbkit%2Fjumpgate|#\/repositories\/crumbkit\/jumpgate/,
  );
  await matrix(page).getByRole("menuitem", { name: "Remove from this page" }).click();
  expect(await columnNames(page)).not.toContain("jumpgate");
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await columnNames(page)).not.toContain("jumpgate");
  await page.getByRole("button", { name: "+ Add repository" }).click();
  await page.getByLabel("Repository, as owner/name").fill("jumpgate");
  await page.getByRole("button", { name: "Add crumbkit/jumpgate" }).click();
  await page.locator(".cs-toast").getByRole("button", { name: "Undo" }).click();
  expect(await columnNames(page)).not.toContain("jumpgate");
  await expect(page.locator(".cs-toast")).toBeHidden();
});

test("two repositories show only the rows that reach both, and All rules shows every row, as artboard 69 does", async ({
  page,
}) => {
  const removed = [
    ...OFF,
    ...["board", "flightdeck", "crumbkit", "multiverse", "starmap"].map(
      (name) => `crumbkit/${name}`,
    ),
  ];
  await matchesArtboard(
    page,
    "two-repositories",
    1360,
    [
      ["table thead", `${MATRIX_CARD} thead`],
      ['tr:has-text("Toolchains")', `${MATRIX_CARD} tr:has-text("Toolchains")`],
      [
        'tr:has-text("Documentation budgets")',
        `${MATRIX_CARD} tr:has-text("Documentation budgets")`,
      ],
    ],
    () => openGrouped(page, { removed }),
    ARTBOARD_PAGE,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await columnNames(page)).toEqual(["deadband", "flare"]);
  await expect(page.getByText("Showing 2 of the config's 16 repositories")).toBeVisible();
  await expect(matrix(page)).toContainText(/\d+ rows? reach both\./);
  const single = page.getByRole("region", { name: /Reach only one of them/ });
  await expect(single).toContainText("Job control");
  await expect(matrix(page)).not.toContainText("Job control");
  await page
    .getByRole("group", { name: "Rows" })
    .getByRole("button", { name: "All rules" })
    .click();
  await expect(page).toHaveURL(/rows=all/);
  await expect(matrix(page)).toContainText("Job control");
  await page.getByRole("button", { name: "Reset" }).click();
  expect(await columnNames(page)).toHaveLength(16);
});

test("Categories hides a part of the matrix and keeps a line with its count and Show, as artboard 70 does", async ({
  page,
}) => {
  await matchesArtboard(page, "hide-category", 1360, [[".fd > .pop", ".cs-pop"]], async () => {
    await openGrouped(page, { hidden: ["suites", "written"] });
    await page.getByRole("button", { name: /2 of 4 shown/ }).click();
  });
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const tiles = await page.locator(".cs-tiles").textContent();
  await expect(matrix(page)).toContainText(/Suites are hidden · \d+ rows?/);
  await expect(matrix(page)).toContainText(/Written rules are hidden · \d+ rows?/);
  await expect(matrix(page)).toContainText(/rows shown\. \d+ rows are in hidden categories\./);
  await matrix(page)
    .locator(".cs-hid")
    .filter({ hasText: "Suites" })
    .getByRole("button", {
      name: "Show",
    })
    .click();
  await expect(matrix(page)).not.toContainText("Suites are hidden");
  expect(await page.locator(".cs-tiles").textContent()).toBe(tiles);
});

test("a joined cell opens a panel of its members beside the matrix, as artboard 71 does", async ({
  page,
}) => {
  const open = async () => {
    await openGrouped(page);
    const budgets = matrix(page)
      .locator("tr")
      .filter({ hasText: /^Documentation budgets/ });
    await budgets.getByRole("button").last().click();
  };
  await matchesArtboard(
    page,
    "group-panel",
    1360,
    [
      [".side > .card:last-child > .head", ".cs-panel > .cs-head"],
      [".side > .card:last-child > .row", ".cs-panel > .cs-row"],
    ],
    open,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await open();
  const panel = page.getByRole("region", { name: "Documentation budgets for crumbkit/flare" });
  await expect(panel).toContainText("1 of 2 members that reach flare fails");
  await expect(panel.locator(".cs-mem").first()).toContainText("/rules/standards/agents-md");
  await expect(panel).toContainText("AGENTS.md · 256 / 200 words");
  await expect(panel).toContainText("2 members do not reach crumbkit/flare");
  await panel.getByRole("button", { name: "Close" }).click();
  await expect(panel).toBeHidden();
});

test("at phone width the page stacks its controls and keeps a joined row, as artboard 73 does", async ({
  page,
}) => {
  await matchesArtboard(
    page,
    "narrow",
    390,
    [
      [".fd > .tiles", ".cs-tiles"],
      [".fd > .card", MATRIX_CARD],
    ],
    () => openGrouped(page, { removed: TWO_OFF }),
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const add = page.getByRole("button", { name: "+ Add repository" });
  const box = await add.boundingBox();
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
  const categories = page.getByRole("button", { name: /Categories: all 4/ });
  await expect(categories).toBeVisible();
  // Add repository and Categories share a row, then the Rows choice spans
  // the page, then the Showing caption, as artboard 73 stacks them.
  const categoriesBox = await categories.boundingBox();
  expect(categoriesBox?.y).toBe(box?.y);
  const rows = await page.getByRole("group", { name: "Rows" }).boundingBox();
  expect(rows?.y ?? 0).toBeGreaterThan((box?.y ?? 0) + (box?.height ?? 0));
  expect(rows?.width ?? 0).toBeGreaterThan(340);
  const showing = await page.getByText("Showing 2 of the config's 16 repositories").boundingBox();
  expect(showing?.y ?? 0).toBeGreaterThan((rows?.y ?? 0) + (rows?.height ?? 0));
  // The heading is set in capitals, so its words are matched without case.
  await expect(matrix(page).getByRole("heading", { level: 2 })).toHaveText(
    /^By repository · 6 shared rows$/i,
    { useInnerText: true },
  );
  await expect(matrix(page)).toContainText("5 rows reach only one of them. All rules shows them.");
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await expect(
    matrix(page)
      .locator("tr")
      .filter({ hasText: /^Toolchains/ }),
  ).toBeVisible();
});

test("a column whose newest report cannot be read says no report and stays, and an unreadable member names itself, as artboard 74 does", async ({
  page,
}) => {
  await matchesArtboard(
    page,
    "degraded",
    1360,
    // Artboard 74 crops its matrix to three columns and drops the Checker
    // column, so the comparison takes the Toolchains row's cells.
    [
      ['tr:has-text("Toolchains") td.r', `${MATRIX_CARD} tr:has-text("Toolchains") td.cs-r`],
      [
        'tr:has-text("Toolchains") td.r:last-child',
        `${MATRIX_CARD} tr:has-text("Toolchains") td.cs-r:last-child`,
      ],
    ],
    () => openGrouped(page, { removed: [], path: degraded }),
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await columnNames(page)).toEqual(["multiverse", "flare", "service-contracts"]);
  const toolchains = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Toolchains/ });
  await expect(toolchains).toContainText("not readable");
  await expect(toolchains).toContainText("python unreadable");
  await expect(toolchains.locator(".cs-chip").last()).toHaveText("no report");
  // The shared-rules filter counts only read columns, so the budgets row,
  // which reaches flare alone among them, shows under All rules, where the
  // no-report column says so in its cell.
  const budgets = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Documentation budgets/ });
  await expect(budgets).toHaveCount(0);
  await page
    .getByRole("group", { name: "Rows" })
    .getByRole("button", { name: "All rules" })
    .click();
  await expect(budgets.locator(".cs-chip")).toHaveText(["failing", "no report"]);
  await expect(matrix(page)).toContainText(
    "crumbkit/service-contracts: the newest report could not be read (flightdeck::compliance::invalid_report at rows[4].result). It stays on this page for your next visit until you remove it.",
  );
});

test("the grouped Compliance page passes axe with a panel open", async ({ page }) => {
  await openGrouped(page);
  const budgets = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Documentation budgets/ });
  await budgets.getByRole("button").last().click();
  await expectNoAccessibilityViolations(page);
});

/** The width of the whole document, which grows when anything spills past the page. */
async function documentWidth(page: Page): Promise<number> {
  return page.evaluate(() => document.documentElement.scrollWidth);
}

for (const width of [1440, 390]) {
  test(`with all 16 repositories shown the page is no wider than a ${width} px window, as artboard 73 scrolls only the matrix`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 900 });
    await openGrouped(page, { removed: [] });
    expect(await columnNames(page)).toHaveLength(16);
    expect(await documentWidth(page)).toBeLessThanOrEqual(width);
  });

  test(`with all 16 repositories shown the matrix scrolls sideways inside its card in a ${width} px window`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 900 });
    await openGrouped(page, { removed: [] });
    expect(await columnNames(page)).toHaveLength(16);
    const scroller = matrix(page).locator(".cs-scroll");
    const sizes = await scroller.evaluate((element) => ({
      scroll: element.scrollWidth,
      client: element.clientWidth,
      overflow: getComputedStyle(element).overflowX,
    }));
    expect(sizes.overflow).toBe("auto");
    expect(sizes.scroll).toBeGreaterThan(sizes.client);
    await scroller.evaluate((element) => {
      element.scrollLeft = 200;
    });
    expect(await scroller.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  });
}

test("after Reset the page is no wider than its window", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await openGrouped(page);
  await page.getByRole("button", { name: "Reset" }).click();
  expect(await columnNames(page)).toHaveLength(16);
  expect(await documentWidth(page)).toBeLessThanOrEqual(1440);
});

/**
 * Opens all 16 repositories in a `width` px window, scrolls the matrix to its
 * right edge and opens the last column's menu, returning the scroller and the
 * scroll position it had before the menu opened.
 */
async function openLastColumnMenu(page: Page, width: number) {
  await page.setViewportSize({ width, height: 900 });
  await openGrouped(page, { removed: [] });
  expect(await columnNames(page)).toHaveLength(16);
  const scroller = matrix(page).locator(".cs-scroll");
  await scroller.evaluate((element) => {
    element.scrollLeft = element.scrollWidth;
  });
  // Pointing at the header shows its options button, which widens the cell,
  // so the position is read once the button is in view and before it is clicked.
  const last = matrix(page).locator("thead th.cs-r").last();
  await last.hover();
  const trigger = last.getByRole("button", { name: /^Options for / });
  await trigger.scrollIntoViewIfNeeded();
  const before = await scroller.evaluate((element) => element.scrollLeft);
  expect(before).toBeGreaterThan(0);
  await trigger.click();
  await expect(page.getByRole("menu")).toBeVisible();
  return { scroller, before };
}

for (const width of [1440, 390]) {
  test(`with all 16 repositories shown and the last column's menu open, the page is no wider than a ${width} px window and the menu shows whole inside it`, async ({
    page,
  }) => {
    const { scroller, before } = await openLastColumnMenu(page, width);
    expect(await documentWidth(page)).toBeLessThanOrEqual(width);
    expect(await scroller.evaluate((element) => getComputedStyle(element).overflowX)).toBe("auto");
    expect(await scroller.evaluate((element) => element.scrollLeft)).toBe(before);
    const box = await page.getByRole("menu").boundingBox();
    expect(box).not.toBeNull();
    if (box === null) return;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(900);
  });

  test(`with all 16 repositories shown in a ${width} px window, the last column's menu takes the keys and removes its column`, async ({
    page,
  }) => {
    await openLastColumnMenu(page, width);
    const menu = page.getByRole("menu");
    const remove = menu.getByRole("menuitem", { name: "Remove from this page" });
    const open = menu.getByRole("menuitem", { name: "Open its page" });
    await expect(remove).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await expect(open).toBeFocused();
    await expect(open).toHaveAttribute("href", /#\/repositories\//);
    await page.keyboard.press("ArrowUp");
    await expect(remove).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(menu).toBeHidden();
    const last = matrix(page).locator("thead th.cs-r").last();
    const trigger = last.getByRole("button", { name: /^Options for / });
    await expect(trigger).toBeFocused();
    await trigger.click();
    await menu.getByRole("menuitem", { name: "Remove from this page" }).click();
    expect(await columnNames(page)).toHaveLength(15);
  });
}

/**
 * The words and type of a line of artboard 75 or of the page: its text with
 * its spaces folded, its size and colour, and the text it sets in the mono
 * face. A line of text is too full of glyphs for a pixel share to tell its
 * words from a font's hinting, as for artboard 60's chips, so the lines are
 * compared by these.
 */
async function lineOf(element: Locator) {
  return element.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return {
      text: (node.textContent ?? "").replace(/\s+/g, " ").trim(),
      fontSize: style.fontSize,
      color: style.color,
      mono: [...node.querySelectorAll("*")]
        .filter((each) => /mono/i.test(getComputedStyle(each).fontFamily))
        .map((each) => each.textContent),
    };
  });
}

test("the last line and the Rules page's headline say the newest report named the commit, as artboard 75 does", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setContent(readFileSync(join(artboards, "imposed-commit.html.txt"), "utf8"));
  const foot = await lineOf(page.locator(".fd > .card:first-child > .foot"));
  const told = await lineOf(page.locator(".fd > .card:first-child > .foot").nth(1));
  const against = await lineOf(page.locator(".fd > .card:nth-child(2) > .cap"));
  const drifts = await lineOf(page.locator(".fd > .card:nth-child(3) > .cap"));
  await openGrouped(page, { path: newestCommit });
  expect(await lineOf(page.locator('div.cs-cap:has-text("Built against")'))).toEqual(foot);
  await page.goto(`${pathToFileURL(newestCommit).href}#/rules`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await lineOf(page.locator('span.cs-cap:has-text("Against crumbverse")'))).toEqual(against);
  expect(await lineOf(page.locator('span.cs-cap:has-text("drifts in another rule")'))).toEqual(
    drifts,
  );
  await page.goto(`${pathToFileURL(grouped).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await lineOf(page.locator('div.cs-cap:has-text("Built against")'))).toEqual(told);
  await page.goto(`${pathToFileURL(grouped).href}#/rules`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByText(/drifts in another rule/)).toHaveCount(0);
});

test("a group with suites draws as one row among the suites, each cell with its suite's age, as artboard 76 does", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setContent(readFileSync(join(artboards, "group-with-suites.html.txt"), "utf8"));
  // The Checker cell's words, in the column's plain face as "version" is.
  const checker = await lineOf(page.locator('tr:has-text("Tests and reviews") > td.kind'));
  await matchesArtboard(
    page,
    "group-with-suites",
    1360,
    [
      ["table thead", `${MATRIX_CARD} thead`],
      ['tr:has-text("Tests and reviews")', `${MATRIX_CARD} tr:has-text("Tests and reviews")`],
    ],
    () => openGrouped(page, { path: reviews }),
    ARTBOARD_PAGE,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const tests = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Tests and reviews/ });
  await expect(tests.locator(".cs-ids")).toHaveText(/^3 rules, 6 suites · /);
  expect(await lineOf(tests.locator("td.cs-kind"))).toEqual(checker);
  await expect(tests).toContainText("18 d");
  await expect(
    matrix(page)
      .locator("tr")
      .filter({ hasText: /^Review audit/ }),
  ).toHaveCount(0);
});

test("a group cell's panel lists a failing review suite with its sentence, as artboard 77 does", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setContent(readFileSync(join(artboards, "suite-in-panel.html.txt"), "utf8"));
  const away = await lineOf(page.locator(".side > .card:last-child > .cap"));
  const open = async () => {
    await openGrouped(page, { path: panelSample });
    const tests = matrix(page)
      .locator("tr")
      .filter({ hasText: /^Tests and reviews/ });
    await tests.getByRole("button").nth(3).click();
  };
  await matchesArtboard(
    page,
    "suite-in-panel",
    1360,
    [
      [".side > .card:last-child > .head", ".cs-panel > .cs-head"],
      [".side > .card:last-child > .row", ".cs-panel > .cs-row"],
      [".side > .card:last-child .mem", ".cs-panel .cs-mem"],
    ],
    open,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await open();
  const panel = page.getByRole("region", { name: "Tests and reviews for crumbkit/deadband" });
  await expect(panel).toContainText("1 of 2 members that reach deadband fails");
  await expect(panel.locator(".cs-mem").first()).toContainText("/suites/deadband-review");
  await expect(panel.locator(".cs-mem").first()).toContainText("Review audit");
  await expect(panel).toContainText("failed 1 case: boundary-typing.");
  expect(await lineOf(panel.locator('.cs-cap:has-text("do not reach")'))).toEqual(away);
  await expectNoAccessibilityViolations(page);
});
