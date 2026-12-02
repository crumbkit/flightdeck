// The Compliance site in real browsers: compliance.html, the one file that
// `flightdeck compliance build --out` writes, opened from disk and inside a
// frame with Flare's planned policy. It needs target/debug/flightdeck,
// built after `pnpm run build`, so the binary embeds the page.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { type Browser, chromium, expect, type Locator, type Page, webkit } from "@playwright/test";
import {
  BOARD_COLUMN,
  BOARD_CONFIG,
  boardSampleJson,
  emptyBoardSampleJson,
  failedBoardSampleJson,
  OLDER_REPOSITORY,
  olderTrialSampleJson,
  sampleJson,
  trialSampleJson,
  v3SampleJson,
} from "../fixtures/compliance/sample";
import { expectNoAccessibilityViolations, test } from "./checks";

const ui = fileURLToPath(new URL("../..", import.meta.url));
const repository = join(ui, "..");
const artboards = join(ui, "tests/fixtures/compliance/artboards");

/** The policy Flare's frame sends with an HTML share: inline script and style, data: images, nothing else. */
const FLARE_POLICY =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:";

/** Writes the page the binary builds from the repository's fixture reports, and returns its path. */
function builtByFlightdeck(): string {
  const out = mkdtempSync(join(tmpdir(), "compliance-site-"));
  execFileSync(join(repository, "target/debug/flightdeck"), [
    "compliance",
    "build",
    "--config",
    join(repository, "tests/fixtures/compliance/compliance.toml"),
    "--reports",
    join(repository, "tests/fixtures/compliance/reports"),
    "--built-at",
    "2026-11-28T19:52:04Z",
    "--out",
    out,
  ]);
  return join(out, "compliance.html");
}

/**
 * Writes the built page with `json` inside it, as src/compliance/site.rs
 * writes a document, and returns its path. The sample draws the signed
 * artboards' repositories, which the binary's fixtures do not hold.
 */
function pageWith(json: unknown): string {
  const template = readFileSync(join(ui, "dist/compliance.html"), "utf8");
  const element = `<script type="application/json" id="compliance-document">${JSON.stringify(
    json,
  ).replaceAll("<", "\\u003c")}</script>`;
  const out = mkdtempSync(join(tmpdir(), "compliance-sample-"));
  const path = join(out, "compliance.html");
  writeFileSync(
    path,
    template.replace("<!--flightdeck:compliance-document-->", () => element),
  );
  return path;
}

const sample = pageWith(sampleJson);

const trialSample = pageWith(trialSampleJson());

const olderTrialSample = pageWith(olderTrialSampleJson());

const boardSample = pageWith(boardSampleJson());

const emptyBoardSample = pageWith(emptyBoardSampleJson());

const failedBoardSample = pageWith(failedBoardSampleJson());

const v3Sample = pageWith(v3SampleJson());

/** Records every request `page` makes after the first one, which loads the file itself. */
function requestsAfterLoad(page: Page): string[] {
  const seen: string[] = [];
  page.on("request", (request) => seen.push(request.url()));
  return seen;
}

/** Opens the Compliance page, the Rules page and one repository's page by their links, checking each draws. */
async function visitEveryPage(page: Page) {
  await expect(page.getByRole("heading", { level: 1 })).toContainText(/fail|current/);
  await page.getByRole("link", { name: "Rules", exact: true }).click();
  await expect(page.getByRole("heading", { level: 1 })).toContainText(/rules? reach/);
  await page.getByRole("link", { name: "Compliance", exact: true }).click();
  const matrix = page.getByRole("region", { name: /Rules and checks by repository/ });
  await matrix.getByRole("columnheader").nth(2).getByRole("link").click();
  await expect(page.getByRole("heading", { level: 1 })).toContainText(/owner\/app/);
}

for (const [name, engine] of [
  ["Chromium", chromium],
  ["WebKit", webkit],
] as const) {
  test(`in ${name}, the built file opens from disk and draws every page with no other request`, async () => {
    const browser: Browser = await engine.launch();
    try {
      const page = await browser.newPage();
      const file = pathToFileURL(builtByFlightdeck()).href;
      const requests = requestsAfterLoad(page);
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      await page.goto(file);
      await visitEveryPage(page);
      expect(requests.map((url) => url.replace(/#.*$/, ""))).toEqual([file]);
      expect(errors).toEqual([]);
    } finally {
      await browser.close();
    }
  });
}

/**
 * Serves `html` as a Flare share inside a Flare host page at `page`, and
 * returns the URLs the page requested and the policy violations any frame
 * reported, each as "<directive> <blocked URI>". The listener is an init
 * script, which Playwright runs in every frame before the frame's own code.
 */
async function servedAsShare(page: Page, html: string) {
  const host = "https://flare.test/";
  const share = "https://share.flare.test/view";
  const requests: string[] = [];
  const violations: string[] = [];
  page.on("request", (request) => requests.push(request.url()));
  page.on("console", (message) => {
    const text = message.text();
    if (text.startsWith("csp-violation ")) violations.push(text.slice("csp-violation ".length));
  });
  await page.addInitScript(() => {
    document.addEventListener("securitypolicyviolation", (event) => {
      // biome-ignore lint/suspicious/noConsole: the frame's console carries each violation to the test
      console.info(`csp-violation ${event.effectiveDirective} ${event.blockedURI}`);
    });
  });
  await page.route("**/*", async (route) => {
    const url = route.request().url();
    if (url === host) {
      await route.fulfill({
        contentType: "text/html",
        body: `<!doctype html><title>Flare</title><iframe title="share" sandbox="allow-scripts" src="${share}" style="width:1360px;height:900px"></iframe>`,
      });
    } else if (url === share) {
      await route.fulfill({
        contentType: "text/html",
        headers: { "Content-Security-Policy": FLARE_POLICY },
        body: html,
      });
    } else {
      await route.abort();
    }
  });
  await page.goto(host);
  return { host, share, requests, violations, frame: page.frameLocator('iframe[title="share"]') };
}

test("inside a frame with Flare's policy, the file draws every page with no violation and no request", async ({
  page,
}) => {
  const html = readFileSync(builtByFlightdeck(), "utf8");
  const { host, share, requests, violations, frame } = await servedAsShare(page, html);
  await expect(frame.getByRole("heading", { level: 1 })).toContainText("checks fail");
  await frame.getByRole("link", { name: "Rules", exact: true }).click();
  await expect(frame.getByRole("heading", { level: 1 })).toContainText("rules reach");
  await frame.getByRole("link", { name: "Compliance", exact: true }).click();
  const matrix = frame.getByRole("region", { name: /Rules and checks by repository/ });
  await matrix.getByRole("columnheader").nth(2).getByRole("link").click();
  await expect(frame.getByRole("heading", { level: 1 })).toContainText("owner/app");
  expect(violations).toEqual([]);
  expect(requests).toEqual([host, share]);
});

test("inside the same frame, a page that loads an image from the network reports the violation", async ({
  page,
  errors,
}) => {
  // The control for the test above: the listener sees what the policy blocks.
  const html = `<!doctype html><title>control</title><h1>control</h1><img alt="" src="https://images.flare.test/a.png">`;
  const { violations, frame } = await servedAsShare(page, html);
  await expect(frame.getByRole("heading", { level: 1 })).toHaveText("control");
  await expect.poll(() => violations).toEqual(["img-src https://images.flare.test/a.png"]);
  // The browser also logs the violation as an error, which this test expects.
  expect(errors.every((error) => error.includes("Content Security Policy"))).toBe(true);
  errors.length = 0;
});

test("a filtered address reloads the same view", async ({ page }) => {
  await page.goto(pathToFileURL(sample).href);
  await page.getByRole("button", { name: /^Failing/ }).click();
  await page.getByRole("button", { name: "Platform" }).click();
  await page.reload();
  await expect(page.getByRole("button", { name: /^Failing/ })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.getByRole("button", { name: "Platform" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  const heads = page
    .getByRole("region", { name: /Rules and checks by repository/ })
    .getByRole("columnheader");
  await expect(heads).toHaveCount(5);
});

for (const [label, hash] of [
  ["Compliance", "#/"],
  ["Rules", "#/rules"],
  ["repository", "#/repositories/data-pipeline"],
] as const) {
  test(`the ${label} page passes axe`, async ({ page }) => {
    await page.goto(`${pathToFileURL(sample).href}${hash}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expectNoAccessibilityViolations(page);
  });
}

test("the report's run link draws with no underline until hovered, as artboard 55 draws it, and the breadcrumb keeps its underline", async ({
  page,
}) => {
  await page.goto(`${pathToFileURL(sample).href}#/repositories/data-pipeline`);
  const run = page.getByRole("link", { name: "main run #301" });
  await expect(run).toHaveCSS("text-decoration-line", "none");
  await run.hover();
  await expect(run).toHaveCSS("text-decoration-line", "underline");
  const crumb = page.locator(".cs-sub").getByRole("link", { name: "Compliance" });
  await expect(crumb).toHaveCSS("text-decoration-line", "underline");
});

test("the selected failing rule in the measured rules table keeps the regular weight, as artboard 55 draws it", async ({
  page,
}) => {
  await page.goto(`${pathToFileURL(sample).href}#/repositories/data-pipeline`);
  const measured = page.getByRole("region", { name: /Rules measured at/ });
  const selected = measured.getByRole("button", { name: "A Python file stays under 40 KB" });
  await expect(selected).toHaveAttribute("aria-pressed", "true");
  const other = measured.getByRole("button", { name: "Python is at least 3.12" });
  const weight = await other.evaluate((element) => getComputedStyle(element).fontWeight);
  await expect(selected).toHaveCSS("font-weight", weight);
});

/**
 * Returns the share of pixels that differ between two PNG screenshots, over
 * the area both cover: a pixel differs when a channel is more than 48 of 255
 * apart. The comparison runs in the page, which decodes the images.
 */
async function differingShare(page: Page, a: Buffer, b: Buffer): Promise<number> {
  return page.evaluate(
    async ([first, second]) => {
      const load = async (base64: string) => {
        const image = new Image();
        image.src = `data:image/png;base64,${base64}`;
        await image.decode();
        return image;
      };
      const [one, two] = await Promise.all([load(first), load(second)]);
      const width = Math.min(one.width, two.width);
      const height = Math.min(one.height, two.height);
      const pixels = (image: HTMLImageElement) => {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d");
        if (context === null) throw new Error("no canvas");
        context.drawImage(image, 0, 0);
        return context.getImageData(0, 0, width, height).data;
      };
      const p = pixels(one);
      const q = pixels(two);
      let differ = 0;
      for (let at = 0; at < p.length; at += 4) {
        for (let channel = 0; channel < 3; channel += 1) {
          if (Math.abs((p[at + channel] ?? 0) - (q[at + channel] ?? 0)) > 48) {
            differ += 1;
            break;
          }
        }
      }
      return differ / (width * height);
    },
    [a.toString("base64"), b.toString("base64")] as const,
  );
}

/**
 * The most of a page's pixels that may differ from its artboard. The sample
 * holds fewer rules than the artboards show and words the build writes in
 * place of the artboards' sample sentences, so some rows and columns move.
 */
const MOST_DIFFERING = 0.1;

/** The parts of a page compared with the same parts of its artboard: the artboard's selector, then the page's. */
type Parts = readonly (readonly [string, string])[];

const TOP: Parts = [
  [".top", ".cs-top"],
  [".hero", ".cs-hero"],
];

for (const [label, artboard, hash, parts] of [
  [
    "Compliance",
    "compliance.html",
    "#/",
    [...TOP, [".tiles", ".cs-tiles"], [".main > .card", "section[aria-labelledby=matrix-heading]"]],
  ],
  [
    "repository",
    "repository.html",
    "#/repositories/data-pipeline",
    [
      ...TOP,
      [".grid .colm .card", "section[aria-labelledby=measured-heading]"],
      [".grid > .colm:last-child > .card:last-child", "section[aria-labelledby=legend-heading]"],
    ],
  ],
  [
    "Rules",
    "rules.html",
    "#/rules",
    [
      [".main > .tiles", ".cs-tiles"],
      [".main > .card", "section[aria-labelledby=reports-heading]"],
      [".main > .segs", ".cs-segs"],
      [".main > .cols3", ".cs-cols3"],
    ],
  ],
] as const satisfies readonly (readonly [string, string, string, Parts])[]) {
  test(`the ${label} page matches its signed artboard`, async ({ page }) => {
    // The artboards are drawn in the light appearance, so both projects compare in it.
    await page.emulateMedia({ colorScheme: "light" });
    // Artboard 52 is the live page's main column, 1,144 px wide beside its rail.
    await page.setViewportSize({ width: label === "Rules" ? 1144 : 1360, height: 900 });
    // The artboards are kept as text, so the linter leaves their markup as signed.
    await page.setContent(readFileSync(join(artboards, `${artboard}.txt`), "utf8"));
    const drawn: Buffer[] = [];
    for (const [selector] of parts) drawn.push(await page.locator(selector).first().screenshot());
    await page.goto(`${pathToFileURL(sample).href}${hash}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const shot = async () => {
      const shots = [];
      for (const [, selector] of parts)
        shots.push(await page.locator(selector).first().screenshot());
      return shots;
    };
    const mean = async (shots: readonly Buffer[]) => {
      let sum = 0;
      for (const [at, built] of shots.entries()) {
        const artboard = drawn[at];
        if (artboard === undefined) throw new Error(`no artboard part ${at}`);
        sum += await differingShare(page, artboard, built);
      }
      return sum / shots.length;
    };
    const share = await mean(await shot());
    // The control: the same parts with none of the site's styles, which a
    // comparison that cannot tell the livery apart would also pass.
    await page.evaluate(() => {
      for (const style of document.querySelectorAll("style")) style.remove();
    });
    const control = await mean(await shot());
    test.info().annotations.push({
      type: "differing share",
      description: `${share.toFixed(3)} against ${control.toFixed(3)} unstyled`,
    });
    expect(share).toBeLessThan(MOST_DIFFERING);
    expect(share).toBeLessThan(control / 2);
  });
}

/** The rules whose captions artboard 52 draws from a rules/report/v2 report, with each caption. */
const CAPTIONS = [
  ["/rules/toolchains/terraform", "pins 1.9.8"],
  ["/rules/privacy/customer-names", "applied when a body is evaluated"],
  ["/rules/containers/no-latest", "applied when a file is evaluated"],
  ["/rules/writing/plain-pr", "a model reads the body against the rubric"],
  ["/rules/db/down-step", "judged by the review audit"],
  ["/rules/payments/v1-signer-owed", "owed by pull request #1460"],
] as const;

test("the Rules page captions each rule's state as its signed artboard does", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1144, height: 900 });
  await page.setContent(readFileSync(join(artboards, "rules.html.txt"), "utf8"));
  const stateOf = (id: string) =>
    page
      .locator("tr", { has: page.getByText(id, { exact: true }) })
      .first()
      .locator("td")
      .last();
  const drawn: Buffer[] = [];
  for (const [id, caption] of CAPTIONS) {
    await expect(stateOf(id)).toContainText(caption);
    drawn.push(await stateOf(id).screenshot());
  }
  await page.goto(`${pathToFileURL(sample).href}#/rules`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const more = page.getByRole("button", { name: /^Show \d+ more rules/ });
  if (await more.isVisible()) await more.click();
  for (const [at, [id, caption]] of CAPTIONS.entries()) {
    const cell = stateOf(id);
    await expect(cell.locator(".cs-cap")).toHaveText(caption);
    const artboard = drawn[at];
    if (artboard === undefined) throw new Error(`no artboard cell ${id}`);
    const share = await differingShare(page, artboard, await cell.screenshot());
    test
      .info()
      .annotations.push({ type: `differing share of ${id}`, description: share.toFixed(3) });
    expect(share, id).toBeLessThan(MOST_DIFFERING);
  }
});

/**
 * The parts of the Compliance page with trial rows that signed artboard 60
 * draws: the artboard's selector, then the page's. The In trial heading is
 * compared by its pixels; the chip, the tag and the tile are too small and
 * too full of text for a pixel share to tell their livery from a font's
 * hinting, so they are compared by their computed styles.
 */
const TRIAL_HEADING: Parts = [["tr.grp.trial", "tr.cs-grp.cs-trial"]];

/**
 * The parts of artboard 60 whose computed styles the page must match: the
 * artboard's selector, then the page's. Each is the first of its kind in
 * the artboard, which is artboard 60's.
 */
const TRIAL_STYLED: Parts = [
  [".chip.state.trial.red", ".cs-chip.cs-trial.cs-failing"],
  [".chip.state.trial.green", ".cs-chip.cs-trial.cs-current"],
  [".tag-trial", ".cs-tag-trial"],
  [".tiles.five .tile.muted", ".cs-tile.cs-muted"],
];

/**
 * The computed styles that make a trial element read as one: its dashed
 * border and the border's colour, its fill, its text's colour, and its
 * corners and type.
 */
async function trialLivery(element: Locator) {
  return element.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return {
      borderStyle: style.borderTopStyle,
      borderColor: style.borderTopColor,
      background: style.backgroundColor,
      color: style.color,
      radius: style.borderTopLeftRadius,
      fontSize: style.fontSize,
      mono: /mono/i.test(style.fontFamily),
    };
  });
}

test("the Compliance page with trial rows matches its signed artboard 60", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "trial-rows.html.txt"), "utf8"));
  const drawn: Buffer[] = [];
  for (const [selector] of TRIAL_HEADING)
    drawn.push(await page.locator(selector).first().screenshot());
  const signed = [];
  for (const [selector] of TRIAL_STYLED) signed.push(await trialLivery(page.locator(selector)));
  await page.goto(pathToFileURL(trialSample).href);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^No counted check fails/);
  const built = [];
  for (const [, selector] of TRIAL_STYLED) built.push(await trialLivery(page.locator(selector)));
  expect(built).toEqual(signed);
  const shot = async () => {
    const shots = [];
    for (const [, selector] of TRIAL_HEADING)
      shots.push(await page.locator(selector).first().screenshot());
    return shots;
  };
  const mean = async (shots: readonly Buffer[]) => {
    let sum = 0;
    for (const [at, built] of shots.entries()) {
      const artboard = drawn[at];
      if (artboard === undefined) throw new Error(`no artboard part ${at}`);
      sum += await differingShare(page, artboard, built);
    }
    return sum / shots.length;
  };
  const shots = await shot();
  const out = process.env.TRIAL_SHOTS;
  if (out !== undefined) {
    writeFileSync(join(out, "trial-page.png"), await page.screenshot({ fullPage: true }));
  }
  const share = await mean(shots);
  await page.evaluate(() => {
    for (const style of document.querySelectorAll("style")) style.remove();
  });
  const control = await mean(await shot());
  test.info().annotations.push({
    type: "differing share",
    description: `${share.toFixed(3)} against ${control.toFixed(3)} unstyled`,
  });
  expect(share).toBeLessThan(MOST_DIFFERING);
  expect(share).toBeLessThan(control / 2);
});

/** The trial elements of artboards 60 and 62: the artboard's selector, then the page's. */
const TRIAL_ELEMENTS: Parts = [
  [".chip.state.trial", ".cs-chip.cs-trial"],
  [".tag-trial", ".cs-tag-trial"],
  [".tile.muted", ".cs-tile.cs-muted"],
  ["tr.grp.trial", "tr.cs-grp.cs-trial"],
];

// Artboard 61 is artboard 46's page with none of the trial elements; the
// artboard 46 comparison above checks how that page looks.
test("the Compliance page with no trial row draws none of the trial elements, as signed artboard 61 does", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "trial-rows.html.txt"), "utf8"));
  const empty = page.locator("section").nth(1);
  await expect(empty.locator(".ab-label")).toHaveText(/^61 /);
  const signed = [];
  for (const [selector] of TRIAL_ELEMENTS) signed.push(await empty.locator(selector).count());
  const signedTiles = await empty.locator(".tiles > .tile").count();
  const signedNote = await empty.getByText("See the trial list").count();
  await page.goto(`${pathToFileURL(sample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const built = [];
  for (const [, selector] of TRIAL_ELEMENTS) built.push(await page.locator(selector).count());
  expect(built).toEqual(signed);
  expect(signed).toEqual([0, 0, 0, 0]);
  await expect(page.locator(".cs-tiles > *")).toHaveCount(signedTiles);
  await expect(page.locator(".cs-tiles.cs-five")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "See the trial list" })).toHaveCount(signedNote);
  await expect(page.getByRole("region", { name: /^Trial ·/ })).toHaveCount(0);
});

/** The In trial heading's words when a report is older than the trial rules, with its name and day left open. */
const OLDER_HEADING =
  /^In trial · not counted · (\S+)'s report is from (\d+ \w+), before the trial rules, so it shows none$/;

/** The Trial list's sentence that names a report older than the trial rules. */
const OLDER_SENTENCE =
  /^Reports older than the trial rules: (\S+) \((\d+ \w+)\)\. Fetch again to see them\.$/;

test("the Compliance page with an older report and a column with no report draws them as signed artboard 62 does", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "trial-rows.html.txt"), "utf8"));
  const degraded = page.locator("section").nth(2);
  await expect(degraded.locator(".ab-label")).toHaveText(/^62 /);
  const noReport = degraded.locator(".chip.state.trial", { hasText: /^no report$/ });
  const signedChip = await trialLivery(noReport);
  const heading = ((await degraded.locator("tr.grp.trial td").textContent()) ?? "")
    .replace(/\s*new$/, "")
    .trim();
  expect(heading).toMatch(OLDER_HEADING);
  await expect(degraded.getByText(OLDER_SENTENCE)).toHaveCount(1);
  await page.goto(`${pathToFileURL(olderTrialSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const built = page.locator(".cs-chip.cs-trial", { hasText: /^no report$/ });
  await expect(built.first()).toBeVisible();
  expect(await trialLivery(built)).toEqual(signedChip);
  await expect(page.locator("tr.cs-grp.cs-trial td")).toHaveText(OLDER_HEADING);
  await expect(page.locator("tr.cs-grp.cs-trial td")).toContainText(`${OLDER_REPOSITORY}'s report`);
  await expect(page.getByText(OLDER_SENTENCE)).toHaveCount(1);
  await expect(page.getByText(OLDER_SENTENCE)).toContainText(OLDER_REPOSITORY);
});

test("the Compliance page with trial rows passes axe", async ({ page }) => {
  await page.goto(`${pathToFileURL(trialSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

test("the trial note's link moves to the Trial list", async ({ page }) => {
  await page.goto(`${pathToFileURL(trialSample).href}#/`);
  await page.getByRole("button", { name: "See the trial list" }).click();
  await expect(page.getByRole("region", { name: /^Trial ·/ })).toBeFocused();
});

/**
 * The computed styles that make a board column's part read as one: its
 * fill, its text's colour and size, and whether its words are mono.
 */
async function boardLivery(element: Locator) {
  return element.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return {
      background: style.backgroundColor,
      color: style.color,
      fontSize: style.fontSize,
      mono: /mono/i.test(style.fontFamily),
      display: style.display,
    };
  });
}

/** The parts of artboard 63 whose computed styles the page must match: the artboard's selector, then the page's. */
const BOARD_STYLED: Parts = [
  ["th.r.boardcol", "th.cs-boardcol"],
  ["td.r.boardcol", "td.cs-boardcol"],
  [".tag-board", ".cs-tag-board"],
];

test("the Compliance page with the board's own column matches draft artboard 63", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "board-column.html.txt"), "utf8"));
  const normal = page.locator("section").nth(0);
  await expect(normal.locator(".ab-label")).toHaveText(/^63 /);
  const signed = [];
  for (const [selector] of BOARD_STYLED) signed.push(await boardLivery(normal.locator(selector)));
  const signedLink = await normal.locator("th.r.boardcol a").textContent();
  const signedTag = await normal.locator("th.r.boardcol .tag-board").textContent();
  // The labels are set in capitals, so their words come from the text itself.
  const words = async (part: Locator) =>
    ((await part.textContent()) ?? "")
      .replace(/\s+/g, " ")
      .replace(/\s*new$/, "")
      .trim();
  const signedHeading = await words(normal.locator(".card .head .lab").first());
  const signedTerms = await normal.locator("dl.kv dt").allInnerTexts();
  const signedCard = await words(normal.locator(".card .lab", { hasText: "This board's report" }));
  const signedHeadline = await words(normal.locator("h1"));
  const signedRead = await words(normal.locator("dl.kv dd").nth(2));
  await page.goto(`${pathToFileURL(boardSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const built = [];
  for (const [, selector] of BOARD_STYLED) built.push(await boardLivery(page.locator(selector)));
  expect(built).toEqual(signed);
  const matrix = page.getByRole("region", { name: /Rules and checks by repository/ });
  // The board's column comes first, headed as the artboard heads it.
  const first = matrix.getByRole("columnheader").nth(2);
  expect([signedLink, signedTag]).toEqual(["this board", "board · /"]);
  await expect(first.getByRole("link")).toHaveText("this board");
  await expect(first.locator(".cs-tag-board")).toHaveText("board · /");
  await expect(first).toHaveClass(/cs-boardcol/);
  await expect(first.getByRole("link")).toHaveAccessibleName(
    new RegExp(`^this board, ${BOARD_COLUMN}, board · /`),
  );
  expect(signedHeading).toMatch(/^Rules and checks by repository · 1 board and \d+ repositories$/);
  await expect(page.locator("#matrix-heading")).toHaveText(
    /^Rules and checks by repository · 1 board and 7 repositories$/,
  );
  const card = page.getByRole("region", { name: signedCard });
  await expect(card.locator("dt")).toHaveText(signedTerms);
  await expect(card.locator("dd").last()).toHaveText(BOARD_CONFIG);
  // The headline counts the board with the repositories as places.
  expect(signedHeadline).toMatch(BOARD_HEADLINE);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(BOARD_HEADLINE);
  // The report was read on the Mac that built the page, at a day and clock.
  expect(signedRead).toMatch(BOARD_READ);
  await expect(card.locator("dd").nth(2)).toHaveText(BOARD_READ);
});

/** The headline of a page with a board column, which counts places. */
const BOARD_HEADLINE = /^\d+ checks? fails? in \d+ places?\b/;

/** The card's Read row when the build ran where the fetch did. */
const BOARD_READ = /^by board rules report --path \/ on this Mac, \d{1,2} [A-Z][a-z]{2} \d\d:\d\d$/;

/** A day and a clock, such as "29 Nov 03:18". */
const DAY_CLOCK = /^\d{1,2} [A-Z][a-z]{2} \d\d:\d\d$/;

test("the board's own page checks the board again with its own command", async ({ page }) => {
  await page.goto(`${pathToFileURL(boardSample).href}#/repositories/${BOARD_COLUMN}`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.locator("pre.cs-code")).toHaveText("board rules report --path /");
  await expect(page.locator("pre.cs-code + .cs-cap")).toContainText("flightdeck compliance fetch");
  await page.goto(`${pathToFileURL(boardSample).href}#/repositories/data-pipeline`);
  await expect(page.locator("pre.cs-code")).toHaveText(
    "board rules report --path /repos/data-pipeline",
  );
});

test("the Compliance page with a board that no rule reaches draws draft artboard 64's caption and dashes", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "board-column.html.txt"), "utf8"));
  const empty = page.locator("section").nth(1);
  await expect(empty.locator(".ab-label")).toHaveText(/^64 /);
  const caption = (await empty.locator(".card .cap").last().textContent()) ?? "";
  const signedDash = await empty.locator("td.r.boardcol.dash").screenshot();
  await page.goto(`${pathToFileURL(emptyBoardSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByText(caption, { exact: true })).toHaveCount(1);
  const cells = page.locator("td.cs-boardcol");
  await expect(cells.first()).toBeVisible();
  expect(await cells.count()).toBe(await page.locator("td.cs-boardcol.cs-dash").count());
  const share = await differingShare(
    page,
    signedDash,
    await page.locator("td.cs-boardcol.cs-dash").first().screenshot(),
  );
  await page.evaluate(() => {
    for (const style of document.querySelectorAll("style")) style.remove();
  });
  const control = await differingShare(
    page,
    signedDash,
    await page.locator("td.cs-boardcol.cs-dash").first().screenshot(),
  );
  test.info().annotations.push({
    type: "differing share",
    description: `${share.toFixed(3)} against ${control.toFixed(3)} unstyled`,
  });
  expect(share).toBeLessThan(MOST_DIFFERING);
  expect(share).toBeLessThan(control / 2);
});

/** The sentence under the matrix when Board refused the board's newest report, with its code and time left open. */
const REFUSED_BOARD =
  /^This board's report could not be read: (\S+)\. Its last report is from (.+)\.$/;

test("the Compliance page with a board whose report Board refused draws draft artboard 65's chips and sentence", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "board-column.html.txt"), "utf8"));
  const degraded = page.locator("section").nth(2);
  await expect(degraded.locator(".ab-label")).toHaveText(/^65 /);
  const signedChip = await trialLivery(
    degraded.locator(".chip.state.amber", { hasText: /^no report$/ }),
  );
  await expect(degraded.getByText(REFUSED_BOARD)).toHaveCount(1);
  const signedTime = REFUSED_BOARD.exec(
    ((await degraded.getByText(REFUSED_BOARD).textContent()) ?? "").replace(/\s+/g, " ").trim(),
  )?.[2];
  expect(signedTime).toMatch(DAY_CLOCK);
  await page.goto(`${pathToFileURL(failedBoardSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const chip = page.locator("td.cs-boardcol .cs-chip", { hasText: /^no report$/ });
  await expect(chip.first()).toBeVisible();
  expect(await trialLivery(chip)).toEqual(signedChip);
  await expect(page.getByText(REFUSED_BOARD)).toHaveCount(1);
  await expect(page.getByText(REFUSED_BOARD)).toContainText("board::query::timeout");
  const builtTime = REFUSED_BOARD.exec(
    (await page.getByText(REFUSED_BOARD).textContent()) ?? "",
  )?.[2];
  expect(builtTime).toMatch(DAY_CLOCK);
  // The headline does not call the board a repository that sent no report.
  await expect(page.getByRole("heading", { level: 1 })).not.toContainText(
    /\b2 repositories sent no report/,
  );
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(BOARD_HEADLINE);
});

test("the Compliance page with the board's own column passes axe", async ({ page }) => {
  await page.goto(`${pathToFileURL(boardSample).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

/**
 * The parts of artboard 72 whose computed styles the page must match: the
 * artboard's selector, then the page's. They are a failing cell's caption,
 * a key entry's label and meaning, and a pattern's matched text, each the
 * first of its kind. They are too small and too full of text for a pixel
 * share to tell their colour from a font's hinting.
 */
const V3_STYLED: Parts = [
  ["td.r .v.bad", ".cs-mx td.cs-r .cs-cap.cs-bad"],
  [".key b", ".cs-key dt"],
  [".key div", ".cs-key div"],
  [".item code", ".cs-code"],
];

/** The computed styles that make a v3 caption, key or matched text read as artboard 72 draws it. */
async function v3Livery(element: Locator) {
  return element.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return {
      color: style.color,
      background: style.backgroundColor,
      borderStyle: style.borderTopStyle,
      borderColor: style.borderTopColor,
      radius: style.borderTopLeftRadius,
      fontSize: style.fontSize,
      fontWeight: style.fontWeight,
      display: style.display,
      mono: /mono/i.test(style.fontFamily),
    };
  });
}

/**
 * The sentences of artboard 72's Failing and Trial lists that the v3
 * sample's findings also make. The match-only sentence says that Board's
 * match-only hides only the expression, so its words differ from the
 * artboard's and it is checked on its own.
 */
const V3_SENTENCES = [
  "docs/architecture.md line 41: src/main.rs:273, and 1 more match.",
  "docs/architecture/performance/warm/decisions.md is at level 5, and the tree stops at level 4.",
  "docs/architecture.md is a level 2 doc, over the 800 words level 2 allows.",
  "3 docs are not linked from the tree. The first is docs/README.md.",
];

test("the Compliance page's v3 captions, key and sentences match artboard 72", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1360, height: 900 });
  await page.setContent(readFileSync(join(artboards, "v3-captions.html.txt"), "utf8"));
  const signed = [];
  for (const [selector] of V3_STYLED) signed.push(await v3Livery(page.locator(selector)));
  const columns = async (selector: string) =>
    page
      .locator(selector)
      .evaluate((node) => getComputedStyle(node).gridTemplateColumns.split(" ").length);
  const signedColumns = await columns(".key");
  // The key entries whose label and meaning the sample shares with the
  // artboard, compared by their pixels.
  const SHARED = ["missing", "3 unlinked", "1 over level", "1 too deep"];
  const drawnKey: Buffer[] = [];
  for (const label of SHARED)
    drawnKey.push(await page.locator(".key div").filter({ hasText: label }).screenshot());
  const sentences = await page.locator(".item .cap").allInnerTexts();
  for (const sentence of V3_SENTENCES) expect(sentences).toContain(sentence);

  await page.goto(pathToFileURL(v3Sample).href);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/fail/);
  const built = [];
  for (const [, selector] of V3_STYLED) built.push(await v3Livery(page.locator(selector)));
  expect(built).toEqual(signed);
  expect(await columns(".cs-key")).toBe(signedColumns);
  const matrix = page.getByRole("region", { name: /Rules and checks by repository/ });
  const captions = await matrix.locator(".cs-cap.cs-bad").allInnerTexts();
  expect(captions).toEqual(
    expect.arrayContaining([
      "1 match",
      "2 matches",
      "missing",
      "1 too deep",
      "1 over level",
      "3 unlinked",
    ]),
  );
  const lists = await page.locator(".cs-item .cs-cap").allInnerTexts();
  for (const sentence of V3_SENTENCES) expect(lists).toContain(sentence);
  expect(lists).toContain(
    "src/pages.rs line 12. The rule quotes match-only, which hides only its expression, and this page shows matched text only for a rule that quotes pattern.",
  );
  await expect(page.locator(".cs-key dt")).toHaveText([
    "1 match",
    "missing",
    "3 unlinked",
    "1 over level",
    "1 too deep",
  ]);
  const keyShare = async () => {
    let sum = 0;
    for (const [at, label] of SHARED.entries()) {
      const drawn = drawnKey[at];
      if (drawn === undefined) throw new Error(`no artboard key entry ${label}`);
      const entry = page
        .locator(".cs-key div")
        .filter({ has: page.getByText(label, { exact: true }) });
      sum += await differingShare(page, drawn, await entry.screenshot());
    }
    return sum / SHARED.length;
  };
  const share = await keyShare();
  await page.evaluate(() => {
    for (const style of document.querySelectorAll("style")) style.remove();
  });
  const control = await keyShare();
  test.info().annotations.push({
    type: "differing share",
    description: `${share.toFixed(3)} against ${control.toFixed(3)} unstyled`,
  });
  expect(share).toBeLessThan(MOST_DIFFERING);
  expect(share).toBeLessThan(control / 2);
});

test("the Compliance page with v3 captions passes axe", async ({ page }) => {
  await page.goto(pathToFileURL(v3Sample).href);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/fail/);
  await expectNoAccessibilityViolations(page);
});
