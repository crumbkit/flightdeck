import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { ComplianceSource } from "@crumbkit/flightdeck-headless/source";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  withBoardColumn,
  withFailedBoardFetch,
  withJoined,
} from "../../headless/src/testDocuments.ts";
import {
  GROUPED_SET,
  groupedSampleJson,
  newestCommitSampleJson,
  OTHERS,
  panelSampleJson,
  reviewsSampleJson,
} from "../../tests/fixtures/compliance/grouped.ts";
import {
  BOARD_COLUMN,
  boardJson,
  REFUSAL_CODE,
  refusedSampleJson,
  sampleDocument,
  sampleJson,
  trialSampleJson,
} from "../../tests/fixtures/compliance/sample.ts";
import { DOCUMENT_ID, inlineSource } from "./inlineSource.ts";
import { Site } from "./Site.tsx";

/** Returns `value`, failing the test when it is missing. */
function present<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("expected a value");
  return value;
}

/** A source that reads `json` as the page's document element would hold it. */
function sourceOf(json: unknown): ComplianceSource {
  return { read: async () => structuredClone(json) };
}

/** Draws the site at `hash` over `json`, the sample by default. */
async function drawAt(hash: string, json: unknown = sampleJson) {
  window.location.hash = hash;
  const view = render(<Site source={sourceOf(json)} />);
  await screen.findByRole("heading", { level: 1 });
  return view;
}

/** Returns the matrix's table. */
function matrix() {
  const card = screen.getByRole("region", { name: /Rules and checks by repository/ });
  return within(card).getByRole("table");
}

/** Returns the names in the first cell of each of the matrix's rule rows. */
function matrixRowNames() {
  return within(matrix())
    .getAllByRole("row")
    .slice(1)
    .filter((row) => !row.classList.contains("cs-grp"))
    .map((row) => within(row).queryAllByRole("cell")[0]?.textContent ?? "")
    .filter((name) => name !== "" && !name.startsWith("Show") && !name.startsWith("Hide"));
}

beforeEach(() => {
  window.location.hash = "";
});

afterEach(() => {
  window.location.hash = "";
});

describe("the Compliance site", () => {
  it("draws one line with the code when the page holds no document", async () => {
    window.location.hash = "";
    const page = document.implementation.createHTMLDocument("empty");
    const { container } = render(<Site source={inlineSource(page)} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toMatch(/^flightdeck::compliance::no_document: /);
    expect(container.children).toHaveLength(1);
  });

  it("draws one line with the field that failed when the document fails the schema", async () => {
    const broken: { data: { rows: { section: string }[] } } = JSON.parse(
      JSON.stringify(sampleJson),
    );
    const first = broken.data.rows[0];
    if (first !== undefined) first.section = "sideways";
    const { container } = render(<Site source={sourceOf(broken)} />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toMatch(
      /^flightdeck::compliance::invalid_document: data\.rows\.0\.section/,
    );
    expect(container.querySelectorAll("table")).toHaveLength(0);
  });

  it("reads the document from the element compliance build writes", async () => {
    const page = document.implementation.createHTMLDocument("site");
    const element = page.createElement("script");
    element.type = "application/json";
    element.id = DOCUMENT_ID;
    element.textContent = JSON.stringify(sampleJson);
    page.body.append(element);
    render(<Site source={inlineSource(page)} />);
    expect(
      await screen.findByRole("heading", { level: 1, name: /checks fail in/ }),
    ).toBeInTheDocument();
  });

  it("names the snapshot's time in the top bar", async () => {
    await drawAt("#/");
    expect(screen.getByRole("banner")).toHaveTextContent("Snapshot of 25 Nov 2026, 06:00 UTC");
  });
});

describe("the Compliance page", () => {
  it("draws each cell state as a word in its colour", async () => {
    await drawAt("#/");
    const table = matrix();
    for (const [word, colour] of [
      ["failing", "cs-failing"],
      ["stale", "cs-stale"],
      ["current", "cs-current"],
    ] as const) {
      const chips = within(table).getAllByText(word, { selector: "span.cs-chip" });
      expect(chips.length).toBeGreaterThan(0);
      for (const chip of chips) expect(chip).toHaveClass(colour);
    }
    expect(within(table).getAllByText("–").length).toBeGreaterThan(0);
  });

  it("says no report in each cell of a column with no report, and draws the other columns", async () => {
    await drawAt("#/");
    const head = within(matrix()).getByRole("link", { name: /^mobile-app, no report/ });
    expect(head).toBeInTheDocument();
    const rows = within(matrix()).getAllByRole("row");
    const agentRow = rows.find((row) => row.textContent?.startsWith("Agent context"));
    const cells = within(present(agentRow)).getAllByRole("cell");
    expect(cells.map((cell) => cell.textContent)).toEqual([
      "Agent context stays under 1,000 words",
      "budget · words",
      "current688 / 1,000",
      "failing1,212",
      "current512 / 1,000",
      "stale9 d",
      "no report",
      "current301 / 1,000",
      "current744 / 1,000",
      "current420 / 1,000",
    ]);
  });

  it("keeps only the rows with a failing cell once the Failing tile is pressed, in the address", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    const all = matrixRowNames().length;
    await user.click(screen.getByRole("button", { name: /^Failing/ }));
    expect(window.location.hash).toBe("#/?tile=failing");
    expect(screen.getByRole("button", { name: /^Failing/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const failing = matrixRowNames();
    expect(failing.length).toBeLessThan(all);
    expect(failing).toContain("A Python file stays under 40 KB");
    expect(failing).not.toContain("Terraform is at least 1.9");
  });

  it("draws the same filtered view when the page opens on a filtered address", async () => {
    await drawAt("#/?show=not_current&tile=failing&group=Platform&rows=all");
    expect(screen.getByRole("button", { name: "Not current" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "Platform" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const heads = within(matrix())
      .getAllByRole("columnheader")
      .slice(2)
      .map((head) => within(head).getByRole("link").textContent);
    expect(heads).toEqual(["infra-terraform", "data-pipeline", "docs-site"]);
    expect(matrixRowNames()).toEqual([
      "A Python file stays under 40 KB",
      "Node is at least 22.12",
      "Python standard audit",
    ]);
  });

  it("keeps the tile when the Show chips change", async () => {
    const user = userEvent.setup();
    await drawAt("#/?tile=stale");
    await user.click(screen.getByRole("button", { name: "Not current" }));
    expect(window.location.hash).toBe("#/?show=not_current&tile=stale");
  });

  it("opens the written rules when their button is pressed", async () => {
    const user = userEvent.setup();
    await drawAt("#/?rows=all");
    const button = screen.getByRole("button", { name: /^Show 7 written rules/ });
    expect(screen.queryByText("Test names are sentences")).not.toBeVisible();
    await user.click(button);
    expect(screen.getByText("Test names are sentences")).toBeVisible();
  });

  it("draws a requirement that holds a closing script tag as text", async () => {
    const json: { data: { rows: { requirement: string | null }[] } } = JSON.parse(
      JSON.stringify(sampleJson),
    );
    const first = json.data.rows[0];
    if (first !== undefined) first.requirement = "</script><img src=x onerror=alert(1)>";
    const { container } = await drawAt("#/", json);
    expect(screen.getAllByText("</script><img src=x onerror=alert(1)>").length).toBeGreaterThan(0);
    expect(container.querySelector("img")).toBeNull();
  });

  it("writes TypeScript with its capitals in the matrix and the stale list", async () => {
    await drawAt("#/");
    expect(within(matrix()).getByText("TypeScript standard audit")).toBeInTheDocument();
    const stale = screen.getByRole("region", { name: /^Stale checks/ });
    expect(within(stale).getByText(/TypeScript standard audit/)).toBeInTheDocument();
    expect(screen.queryByText(/Typescript/)).toBeNull();
  });

  it("gives a zero rule that fails in two repositories one Failing item naming both", async () => {
    await drawAt("#/");
    const failing = screen.getByRole("region", { name: /^Failing · / });
    const items = [...failing.querySelectorAll(".cs-item")].map((item) => item.textContent);
    expect(items.filter((text) => text?.includes("v1 webhook signer"))).toEqual([
      "payments-api, billing-worker · No service still calls the v1 webhook signerThe newest run reports remaining 3 and unknown 0.Run #1184",
    ]);
  });

  it("says what a pin behind the rule pins, with its file in the mono face", async () => {
    await drawAt("#/");
    const failing = screen.getByRole("region", { name: /^Failing · / });
    const note = within(failing).getByText(/line 1 pins 20\.18\.0/);
    expect(note.textContent).toBe(".nvmrc line 1 pins 20.18.0.");
    expect(within(note).getByText(".nvmrc")).toHaveClass("cs-mono");
  });

  it("sets the paths, commits and measures in the lists' notes in the mono face", async () => {
    await drawAt("#/");
    const failing = screen.getByRole("region", { name: /^Failing · / });
    for (const text of ["pipeline/transform/joins.py", "AGENTS.md", "remaining 3", "7f20c4d"]) {
      expect(within(failing).getByText(text)).toHaveClass("cs-mono");
    }
    const stale = screen.getByRole("region", { name: /^Stale checks/ });
    expect(within(stale).getByText("/suites/docs-site-typescript-standard")).toHaveClass("cs-mono");
  });

  it("lists a repository with no report before one whose report is stale", async () => {
    await drawAt("#/");
    const missing = screen.getByRole("region", { name: /Repositories without a current report/ });
    const names = within(missing)
      .getAllByRole("link")
      .filter((link) => link.classList.contains("cs-mono"))
      .map((link) => link.textContent);
    expect(names).toEqual(["mobile-app", "identity-service"]);
  });

  it("links each cell to its repository's page with its rule selected", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    await user.click(within(matrix()).getByRole("link", { name: /^data-pipeline, A Python file/ }));
    expect(window.location.hash).toBe(
      "#/repositories/data-pipeline?rule=%2Frules%2Fpython%2Ffile-size",
    );
    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "data-pipeline fails 1 rule and 1 audit",
      }),
    ).toBeInTheDocument();
  });
});

describe("a repository's page", () => {
  it("draws each rule with its measure, the commit checked and the report's time", async () => {
    await drawAt("#/repositories/data-pipeline?rule=%2Frules%2Fpython%2Ffile-size");
    const report = screen.getByText((_, element) =>
      Boolean(element?.matches("span.cs-cap") && element.textContent?.startsWith("Report from")),
    );
    expect(report.textContent).toBe(
      "Report from main run #301 at 7f20c4d, made at 00:00 UTC on 25 November 2026, 6 h before the snapshot",
    );
    const measured = screen.getByRole("region", { name: /Rules measured at 7f20c4d · 3/ });
    expect(
      within(measured)
        .getAllByRole("cell")
        .map((cell) => cell.textContent),
    ).toContain("1 file over: pipeline/transform/joins.py 46,880");
    const detail = screen.getByRole("region", { name: /^Failing · A Python file/ });
    expect(within(detail).getByText("/rules/python/file-size")).toBeInTheDocument();
    expect(
      within(detail).getByText("board rules report --path /repos/data-pipeline"),
    ).toBeInTheDocument();
  });

  it("lists the failing rule first and sets the paths it measured in the mono face", async () => {
    await drawAt("#/repositories/data-pipeline");
    const measured = screen.getByRole("region", { name: /Rules measured at 7f20c4d · 3/ });
    const names = within(measured)
      .getAllByRole("row")
      .slice(1)
      .map((row) => within(row).getAllByRole("cell")[0]?.textContent);
    expect(names).toEqual([
      "A Python file stays under 40 KB",
      "Agent context stays under 1,000 words",
      "Python is at least 3.12",
    ]);
    expect(within(measured).getByText("pipeline/transform/joins.py")).toHaveClass("cs-mono");
  });

  it("heads the failing panel's table with the budget's unit and sets the commit in the mono face", async () => {
    await drawAt("#/repositories/data-pipeline?rule=%2Frules%2Fpython%2Ffile-size");
    const detail = screen.getByRole("region", { name: /^Failing · A Python file/ });
    expect(within(detail).getByRole("columnheader", { name: "Bytes" })).toBeInTheDocument();
    const value = (term: string) => {
      const given = within(detail).getByText(term).nextElementSibling;
      if (!(given instanceof HTMLElement)) throw new Error(`no value for ${term}`);
      return given;
    };
    expect(within(value("Measured at")).getByText("7f20c4d")).toHaveClass("cs-mono");
  });

  it("names the audit that judges the written rules and the age of its run", async () => {
    await drawAt("#/repositories/data-pipeline");
    const written = screen.getByRole("region", { name: /^Written rules · / });
    expect(within(written).getByText("Judged by the Python standard audit, 1 d ago")).toBeVisible();
  });

  it("moves to another rule's detail when its name is pressed", async () => {
    const user = userEvent.setup();
    await drawAt("#/repositories/data-pipeline");
    await user.click(screen.getByRole("button", { name: "Python is at least 3.12" }));
    expect(window.location.hash).toBe(
      "#/repositories/data-pipeline?rule=%2Frules%2Ftoolchains%2Fpython",
    );
    expect(screen.getByRole("region", { name: "Current · Python is at least 3.12" })).toHaveFocus();
  });

  it("says a repository with no report sent none", async () => {
    await drawAt("#/repositories/mobile-app");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(
      "mobile-app sent no report",
    );
  });

  it("says a repository the snapshot lacks is not in it", async () => {
    await drawAt("#/repositories/nowhere");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(
      "This snapshot has no repository nowhere",
    );
  });
});

describe("the Rules page", () => {
  it("filters the rules by kind, by when they are shown and by state, in the address", async () => {
    const user = userEvent.setup();
    await drawAt("#/rules");
    const table = () => screen.getByRole("region", { name: /^Rules · / });
    expect(within(table()).getByRole("heading")).toHaveTextContent("Rules · 15");
    await user.click(screen.getByRole("button", { name: "obligation" }));
    expect(window.location.hash).toBe("#/rules?kind=obligation");
    expect(within(table()).getByRole("heading")).toHaveTextContent("Rules · 1");
    await user.click(screen.getByRole("button", { name: "All", pressed: false }));
    await act(async () => {});
    await user.click(screen.getByRole("button", { name: "start" }));
    expect(within(table()).getByRole("heading")).toHaveTextContent("Rules · 1");
    await user.click(present(screen.getAllByRole("button", { name: "All" })[2]));
    await user.click(present(screen.getAllByRole("button", { name: "Not current" })[0]));
    expect(window.location.hash).toContain("state=not_current");
    const names = within(table())
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.querySelector(".cs-sub2")?.textContent);
    expect(names).toContain("/rules/python/file-size");
    expect(names).not.toContain("/rules/toolchains/terraform");
  });

  it("lists the five checkers of the signed Rules artboard and the doc-tree, exists and contains checkers in its Checker chips, and no zero checker in its Checkers card", async () => {
    await drawAt("#/rules");
    const chips = screen.getByRole("group", { name: "Checker" });
    expect(
      within(chips)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toEqual([
      "All",
      "budget",
      "version",
      "pattern",
      "doc tree",
      "exists",
      "contains",
      "judged",
      "written",
    ]);
    const card = screen.getByRole("region", { name: /^Checkers/ });
    expect(within(card).queryByText("zero")).toBeNull();
  });

  it("names what a pattern rule quotes beside its checker", async () => {
    const user = userEvent.setup();
    await drawAt("#/rules");
    const more = screen.queryByRole("button", { name: /^Show \d+ more/ });
    if (more !== null) await user.click(more);
    const row = screen
      .getAllByRole("row")
      .find((each) => each.textContent?.includes("/rules/privacy/customer-names"));
    expect(within(present(row)).getByText("pattern · match-only")).toBeInTheDocument();
  });

  it("lists each repository's report with its run, commit and age", async () => {
    await drawAt("#/rules");
    const reports = screen.getByRole("region", { name: /Reports by repository · 8 configured/ });
    const row = within(reports)
      .getAllByRole("row")
      .find((each) => each.textContent?.startsWith("data-pipeline"));
    expect(row?.textContent).toBe("data-pipelinemain run #3017f20c4d6 h9current");
    expect(within(present(row)).getByRole("link")).toHaveAttribute(
      "href",
      "https://github.com/platform/data-pipeline/actions/runs/7000301",
    );
  });
});

describe("a document with a refused report and an unknown checker", () => {
  it("names a checker this build does not know as an unknown checker with its name", async () => {
    await drawAt("#/", refusedSampleJson());
    const row = within(matrix())
      .getAllByRole("row")
      .find((each) => each.textContent?.toLowerCase().includes("changelog"));
    expect(within(present(row)).getAllByRole("cell")[1]).toHaveTextContent("unknown checker regex");
  });

  it("shows a refused report's code in its column and still draws the other columns", async () => {
    await drawAt("#/", refusedSampleJson());
    const head = within(matrix()).getByRole("link", { name: /^legacy-cron, invalid report/ });
    expect(present(head.closest("th") ?? undefined)).toHaveTextContent("invalid_report");
    const missing = screen.getByRole("region", { name: /Repositories without a current report/ });
    expect(missing).toHaveTextContent("flightdeck::compliance::invalid_report");
    const row = within(matrix())
      .getAllByRole("row")
      .find((each) => each.textContent?.includes("Python file stays"));
    const cells = within(present(row)).getAllByRole("cell");
    expect(cells.map((cell) => cell.textContent)).toContain(`not readable${REFUSAL_CODE}`);
    const links = within(present(row))
      .getAllByRole("link")
      .map((link) => link.getAttribute("href"));
    expect(links).toContain("#/repositories/payments-api?rule=%2Frules%2Fpython%2Ffile-size");
    expect(links).toContain("#/repositories/data-pipeline?rule=%2Frules%2Fpython%2Ffile-size");
  });
});

describe("the pages of a document with the fetch's runs (artboards 52, 54 and 55)", () => {
  it("names the imposed set's repository and branch beside the build run", async () => {
    await drawAt("#/");
    const hero = screen.getByRole("note");
    expect(hero).toHaveTextContent("platform-controls · main");
  });

  it("names the run of a repository whose newest run uploaded no report, and links to it", async () => {
    await drawAt("#/");
    const missing = screen.getByRole("region", { name: /Repositories without a current report/ });
    expect(missing).toHaveTextContent(
      "Main run #2310 finished without uploading a controls report, so its 5 rules have no state.",
    );
    expect(missing).toHaveTextContent(
      "Its controls job runs daily and has not run on main since 16 November.",
    );
    expect(within(missing).getByRole("link", { name: "Run #2310" })).toHaveAttribute(
      "href",
      "https://github.com/platform/mobile-app/actions/runs/7002310",
    );
  });

  it("gives the Rules page's report lines the run's note, and a rule only that repository reaches is stale", async () => {
    await drawAt("#/rules");
    const reports = screen.getByRole("region", { name: /Reports by repository/ });
    const line = (name: string) =>
      within(reports)
        .getAllByRole("row")
        .find((each) => each.textContent?.startsWith(name))?.textContent;
    expect(line("mobile-app")).toBe(
      "mobile-appmain run #2310 · finished without uploading a controls reporte19b04f–5no report",
    );
    expect(line("identity-service")).toContain(
      "main run #77 · Its controls job runs daily, and the newest main run is 9 days old.",
    );
    const rules = screen.getByRole("region", { name: /^Rules · / });
    const ios = within(rules)
      .getAllByRole("row")
      .find((each) => each.textContent?.includes("/rules/toolchains/ios-target"));
    expect(ios).toHaveTextContent("stalemobile-app sent no report");
  });

  it("says how many commits the branch has had since the report's run, and what a rule applies to", async () => {
    await drawAt("#/repositories/data-pipeline?rule=/rules/python/file-size");
    expect(screen.getByText("3 commits on main since that run")).toBeVisible();
    const applies = screen.getByText("Applies to").nextElementSibling;
    expect(applies).toHaveTextContent("**/*.py");
    expect(applies?.querySelector(".cs-mono")).toHaveTextContent("**/*.py");
  });

  it("says that the newest run of a repository with no report uploaded none", async () => {
    await drawAt("#/repositories/mobile-app");
    expect(
      screen.getByText("Main run #2310 finished without uploading a controls report."),
    ).toBeVisible();
    const legend = screen.getByRole("region", { name: /How the states are read/ });
    expect(legend).toHaveTextContent(
      "The repository's newest main run uploaded no report, so its rules have no state.",
    );
  });
});

describe("the pages as the signed artboards 52, 54 and 55 order and word them", () => {
  /** Returns the rules table's rows after its Show more button is pressed. */
  async function allRules() {
    const user = userEvent.setup();
    await drawAt("#/rules");
    const more = screen.queryByRole("button", { name: /^Show \d+ more/ });
    if (more !== null) await user.click(more);
    return within(screen.getByRole("region", { name: /^Rules · / }))
      .getAllByRole("row")
      .slice(1);
  }

  /** Returns the cells' text of the rules table's row of `id`. */
  function ruleCells(rows: readonly HTMLElement[], id: string) {
    const found = rows.find((each) => each.textContent?.includes(id));
    return within(present(found))
      .getAllByRole("cell")
      .map((cell) => cell.textContent);
  }

  it("captions a current per-file budget with its largest file", async () => {
    const rows = await allRules();
    expect(ruleCells(rows, "/rules/docs/changelog-entry").at(-1)).toBe("currentlargest 212");
  });

  it("says all 8 of a rule that reaches every repository, one of which sent no report", async () => {
    const rows = await allRules();
    expect(ruleCells(rows, "/rules/agents/context-budget")[4]).toBe("all 8");
  });

  it("lists the stated rules pattern first, then judged, then written, then the obligation", async () => {
    const ids = (await allRules()).map((row) => row.querySelector(".cs-sub2")?.textContent);
    const at = (id: string) => ids.indexOf(id);
    const order = [
      "/rules/privacy/customer-names",
      "/rules/containers/no-latest",
      "/rules/writing/plain-pr",
      "/rules/db/down-step",
      "/rules/payments/v1-signer-owed",
    ].map(at);
    expect(order.every((index) => index >= 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
  });

  it("lists the matrix's measured rules worst first: Agent context, Python file size, Node, Python, the iOS target, Terraform", async () => {
    await drawAt("#/?rows=all");
    const names = matrixRowNames();
    const order = [
      "Agent context stays under 1,000 words",
      "A Python file stays under 40 KB",
      "Node is at least 22.12",
      "Python is at least 3.12",
      "The iOS deployment target is at least 17.0",
      "Terraform is at least 1.9",
    ].map((name) => names.indexOf(name));
    expect(order.every((index) => index >= 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
  });

  it("lists the failing rules with the newest report first", async () => {
    await drawAt("#/");
    const failing = screen.getByRole("region", { name: /^Failing · / });
    const items = [...failing.querySelectorAll(".cs-item")].map(
      (item) => item.textContent?.split(" · ")[0],
    );
    expect(items.slice(0, 3)).toEqual(["data-pipeline", "web-portal", "docs-site"]);
  });

  it("writes Python with its capital in a stale report's note", async () => {
    await drawAt("#/");
    const stale = screen.getByRole("region", { name: /^Stale checks/ });
    expect(stale).toHaveTextContent(/Python rules are stale/);
    expect(stale.textContent).not.toMatch(/python/);
  });

  it("names a version rule's checker as version alone in the measured rules table", async () => {
    await drawAt("#/repositories/data-pipeline");
    const measured = screen.getByRole("region", { name: /Rules measured at 7f20c4d · 3/ });
    const checkers = within(measured)
      .getAllByRole("row")
      .slice(1)
      .map((row) => within(row).getAllByRole("cell")[1]?.textContent);
    expect(checkers).toEqual([
      "budget · bytes per file · max 40,960",
      "budget · words · max 1,000",
      "version",
    ]);
  });

  it("gives the failing panel the rows Rule, Requirement, Purpose, Applies to and Measured at", async () => {
    await drawAt("#/repositories/data-pipeline?rule=%2Frules%2Fpython%2Ffile-size");
    const detail = screen.getByRole("region", { name: /^Failing · A Python file/ });
    const terms = [...detail.querySelectorAll("dt")].map((term) => term.textContent);
    expect(terms).toEqual(["Rule", "Requirement", "Purpose", "Applies to", "Measured at"]);
  });
});

describe("the Compliance page of a document with trial rows (artboards 60 and 62)", () => {
  it("says no counted check fails and notes the trial checks under the headline", async () => {
    await drawAt("#/", trialSampleJson());
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      "No counted check fails in 7 repositories, 3 are stale, and 1 has no current report",
    );
    expect(
      screen.getByText(/trial checks fail and .* stale\. Trial rules warn first/).textContent,
    ).toBe(
      "5 trial checks fail and 3 are stale. Trial rules warn first and are left out of these counts. See the trial list",
    );
  });

  it("draws a fifth, muted tile of the trial checks that keeps the trial rows alone when pressed", async () => {
    await drawAt("#/", trialSampleJson());
    const tile = screen.getByRole("button", { name: /^In trial, not counted/ });
    expect(tile.className).toContain("cs-muted");
    expect(tile.textContent).toBe("In trial, not counted85 failing · 3 stale");
    expect(tile.parentElement?.className).toBe("cs-tiles cs-five");
    await userEvent.click(tile);
    expect(window.location.hash).toBe("#/?tile=trial");
    expect(matrixRowNames().every((name) => name.endsWith("trial"))).toBe(true);
  });

  it("draws the trial rows under the In trial heading at the end of the matrix, with the trial tag and dashed chips", async () => {
    await drawAt("#/", trialSampleJson());
    const rows = within(matrix()).getAllByRole("row");
    const heading = rows.findIndex((row) => row.classList.contains("cs-trial"));
    expect(rows[heading]?.textContent).toBe(
      "In trial · warns only, not counted in the headline, the tiles, the column counts or a group",
    );
    const after = rows.slice(heading + 1).filter((row) => !row.hidden);
    const names = after.map((row) => within(row).queryAllByRole("cell")[0]?.textContent ?? "");
    expect(names.slice(0, 4).every((name) => name.endsWith("trial"))).toBe(true);
    const chips = after[0]?.querySelectorAll(".cs-chip.cs-trial") ?? [];
    expect(chips.length).toBeGreaterThan(0);
    const before = rows.slice(0, heading);
    expect(before.some((row) => row.querySelector(".cs-tag-trial") !== null)).toBe(false);
  });

  it("opens the written trial rules from the button beside their names", async () => {
    await drawAt("#/", trialSampleJson());
    const toggle = screen.getByRole("button", { name: "Show 1 written trial rule ▸" });
    expect(toggle.closest("tr")?.textContent).toContain("down-step");
    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(toggle.textContent).toBe("Hide the 1 written trial rule ▾");
  });

  it("lists the trial checks in a Trial list beside Failing, and says no counted check fails", async () => {
    await drawAt("#/", trialSampleJson());
    const failing = screen.getByRole("region", { name: /^Failing/ });
    expect(within(failing).getByText("No counted check fails.")).toBeInTheDocument();
    const trial = screen.getByRole("region", { name: "Trial · 5 failing, 3 stale" });
    expect(within(trial).getByText("Warns only")).toBeInTheDocument();
    expect(trial.querySelectorAll(".cs-item").length).toBeGreaterThan(0);
    await userEvent.click(screen.getByRole("button", { name: "See the trial list" }));
    expect(trial).toHaveFocus();
  });

  it("rolls the group up over its counted members and says where only trial members reach", async () => {
    await drawAt("#/", trialSampleJson());
    const card = screen.getByRole("region", { name: /^Group roll-up/ });
    expect(within(card).getByText("Counts only counted members")).toBeInTheDocument();
    expect(within(card).getByText("6 members, 5 in trial")).toBeInTheDocument();
    expect(within(card).getAllByText("trial only").length).toBeGreaterThan(0);
    expect(within(card).getAllByText(/^\+\d trial$/).length).toBeGreaterThan(0);
  });

  it("tags a trial rule on the Rules page", async () => {
    await drawAt("#/rules", trialSampleJson());
    const row = screen.getByText("/rules/python/file-size").closest("tr");
    expect(row?.querySelector(".cs-tag-trial")?.textContent).toBe("trial");
  });
});

describe("the Compliance page of a document with no trial row (artboard 61)", () => {
  it("draws no trial note, no fifth tile, no In trial heading, no Trial list and no roll-up", async () => {
    await drawAt("#/");
    expect(screen.queryByText(/Trial rules warn first/)).toBeNull();
    expect(screen.queryByRole("button", { name: /^In trial/ })).toBeNull();
    expect(matrix().querySelector(".cs-trial")).toBeNull();
    expect(screen.queryByRole("region", { name: /^Trial/ })).toBeNull();
    expect(screen.queryByRole("region", { name: /^Group roll-up/ })).toBeNull();
  });
});

describe("the tiles' counts while a tile narrows the matrix", () => {
  /** The count the tile labelled `label` shows. */
  function tileCount(label: RegExp): string {
    const tile = screen.getByRole("button", { name: label });
    return tile.querySelector(".cs-big")?.textContent ?? "";
  }

  afterEach(() => {
    window.localStorage.clear();
  });

  it("keeps the headline and every tile's count when No report is pressed", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    const headline = screen.getByRole("heading", { level: 1 }).textContent;
    const before = [/^Failing/, /^Stale/, /^Current/].map(tileCount);
    await user.click(screen.getByRole("button", { name: /^No report/ }));
    expect(window.location.hash).toBe("#/?tile=no_report");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(headline);
    expect([/^Failing/, /^Stale/, /^Current/].map(tileCount)).toEqual(before);
  });

  it("drops the Failing tile's count when the reader removes a failing repository", async () => {
    await drawAt("#/");
    const before = Number(tileCount(/^Failing/));
    window.localStorage.setItem(
      "flightdeck.compliance.view.platform-standard",
      JSON.stringify({ v: 1, removed: ["web-portal"], hidden: [] }),
    );
    cleanup();
    await drawAt("#/");
    expect(Number(tileCount(/^Failing/))).toBeLessThan(before);
  });
});

describe("a column header's menu", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  it("is opened by a button that says it opens the column's options, and takes the focus", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    const trigger = within(matrix()).getByRole("button", { name: "Options for payments-api" });
    expect(trigger).toHaveAttribute("aria-haspopup", "menu");
    await user.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(within(matrix()).getByRole("menuitem", { name: "Remove from this page" })).toHaveFocus();
  });

  it("closes on Escape and gives the focus back to its button", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    const trigger = within(matrix()).getByRole("button", { name: "Options for payments-api" });
    await user.click(trigger);
    await user.keyboard("{Escape}");
    expect(within(matrix()).queryByRole("menu")).toBeNull();
    expect(trigger).toHaveFocus();
  });

  it("closes on a click outside it", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    await user.click(within(matrix()).getByRole("button", { name: "Options for payments-api" }));
    await user.click(screen.getByRole("heading", { level: 1 }));
    expect(within(matrix()).queryByRole("menu")).toBeNull();
  });

  it("moves between its items with the arrow keys", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    await user.click(within(matrix()).getByRole("button", { name: "Options for payments-api" }));
    await user.keyboard("{ArrowDown}");
    expect(within(matrix()).getByRole("menuitem", { name: "Open its page" })).toHaveFocus();
    await user.keyboard("{ArrowUp}");
    expect(within(matrix()).getByRole("menuitem", { name: "Remove from this page" })).toHaveFocus();
  });

  it("removes the column when Remove from this page is chosen", async () => {
    const user = userEvent.setup();
    await drawAt("#/");
    await user.click(within(matrix()).getByRole("button", { name: "Options for payments-api" }));
    await user.click(within(matrix()).getByRole("menuitem", { name: "Remove from this page" }));
    expect(within(matrix()).queryByRole("link", { name: /^payments-api/ })).toBeNull();
  });
});

describe("the Compliance page of a document without [matrix] (signed artboard 54)", () => {
  /** Returns the matrix's header cell of the column named `name`. */
  function columnHead(name: string): HTMLElement {
    const heads = within(matrix()).getAllByRole("columnheader");
    return present(heads.find((head) => head.querySelector("a")?.textContent === name));
  }

  it("heads each column with its name in the mono face and its report's age, a stale chip or a no report chip", async () => {
    await drawAt("#/");
    expect(columnHead("payments-api")).toHaveTextContent(/^payments-api.*report 3 h$/);
    const stale = columnHead("identity-service");
    expect(stale).toHaveTextContent("report 9 d");
    expect(within(stale).getByText("stale", { selector: "span.cs-chip" })).toBeInTheDocument();
    const missing = columnHead("mobile-app");
    expect(
      within(missing).getByText("no report", { selector: "span.cs-chip" }),
    ).toBeInTheDocument();
    expect(columnHead("payments-api").querySelector("a")).toHaveAccessibleName(
      "payments-api, report 3 h",
    );
  });

  it("captions the matrix with what sits under each name and heads its first column Rule or check", async () => {
    await drawAt("#/");
    const card = screen.getByRole("region", { name: /Rules and checks by repository/ });
    expect(card.querySelector(".cs-head")).toHaveTextContent(
      "Under each name: the age of its newest report at the snapshot. Under a suite's state: run age · commits since.",
    );
    expect(within(matrix()).getAllByRole("columnheader")[0]?.textContent).toBe("Rule or check");
  });

  it("draws Show and its note on the left and Group on the right of one row above the tiles", async () => {
    await drawAt("#/");
    const note = screen.getByText("Filters run in the page, and they change nothing.");
    const row = present(note.parentElement?.parentElement ?? undefined);
    expect(within(row).getByRole("group", { name: "Show" })).toBeInTheDocument();
    expect(within(row).getByRole("group", { name: "Group" })).toBeInTheDocument();
    expect(within(row).queryByRole("group", { name: "Rows" })).toBeNull();
  });

  it("writes each cell of a column with no report as plain grey text", async () => {
    await drawAt("#/?rows=all");
    const rows = within(matrix()).getAllByRole("row");
    const agentRow = present(rows.find((row) => row.textContent?.startsWith("Agent context")));
    const cell = present(within(agentRow).getAllByRole("cell")[6]);
    expect(cell.querySelector(".cs-chip")).toBeNull();
    expect(cell.querySelector(".cs-cap")?.textContent).toBe("no report");
  });

  it("draws under the matrix the key and the stale line, with no legend of values and no note on the missing column", async () => {
    await drawAt("#/");
    const card = screen.getByRole("region", { name: /Rules and checks by repository/ });
    expect(card).not.toHaveTextContent("Under a version rule");
    expect(card).not.toHaveTextContent("It stays on this page");
    expect(card).toHaveTextContent(/Stale means/);
  });
});

describe("Add repository's options (artboard 67)", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  it("tints every cell of the column it adds, as artboard 68 does", async () => {
    window.localStorage.setItem(
      "flightdeck.compliance.view.platform-standard",
      JSON.stringify({ v: 1, removed: ["payments-api"], hidden: [] }),
    );
    const user = userEvent.setup();
    await drawAt("#/");
    expect(matrix().querySelectorAll(".cs-added")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "+ Add repository" }));
    await user.click(screen.getByRole("button", { name: "Add payments-api" }));
    const lines = [...matrix().querySelectorAll("tr")].filter(
      (row) => row.querySelector("td.cs-r") !== null,
    );
    expect(lines.length).toBeGreaterThan(0);
    expect(matrix().querySelectorAll("td.cs-added")).toHaveLength(lines.length);
    expect(matrix().querySelectorAll("th.cs-added")).toHaveLength(1);
  });

  it("says when each option's report was read, and at which commit", async () => {
    window.localStorage.setItem(
      "flightdeck.compliance.view.platform-standard",
      JSON.stringify({ v: 1, removed: ["payments-api"], hidden: [] }),
    );
    const user = userEvent.setup();
    await drawAt("#/");
    await user.click(screen.getByRole("button", { name: "+ Add repository" }));
    const dialog = screen.getByRole("dialog", { name: "Add a repository" });
    expect(within(dialog).getByText(/^Report read /).textContent).toMatch(
      /^Report read 3 h ago · commit [0-9a-f]{7}$/,
    );
  });
});

describe("a grouped Compliance page (artboards 66 to 74)", () => {
  /** Draws the grouped sample with `removed` stored as the reader's choice, artboard 66's nine by default. */
  async function drawGrouped(
    removed: readonly string[] = OTHERS.map((name) => `crumbkit/${name}`),
    hidden: readonly string[] = [],
  ) {
    window.localStorage.setItem(
      `flightdeck.compliance.view.${GROUPED_SET}`,
      JSON.stringify({ v: 1, removed, hidden }),
    );
    return drawAt("#/", groupedSampleJson());
  }

  afterEach(() => {
    window.localStorage.clear();
  });

  it("copies a stored view into the address without adding a history entry", async () => {
    const entries = window.history.length;
    await drawGrouped(["crumbkit/jumpgate"], ["suites"]);
    // The page writes the address in an effect, which can run after the
    // heading is drawn.
    await waitFor(() =>
      expect(window.location.hash).toBe("#/?removed=crumbkit%2Fjumpgate&hidden=suites"),
    );
    expect(window.history.length).toBe(entries + 1);
  });

  it("keeps the view in the address beside the page's filters when a tile is pressed", async () => {
    const user = userEvent.setup();
    await drawGrouped(["crumbkit/jumpgate"]);
    await user.click(screen.getByRole("button", { name: /^Failing/ }));
    expect(window.location.hash).toBe("#/?tile=failing&removed=crumbkit%2Fjumpgate");
  });

  it("sizes its repository columns by how many it draws, as artboards 66, 68, 69 and 74 do", async () => {
    const two = [...OTHERS, "board", "flightdeck", "crumbkit", "multiverse", "starmap"].map(
      (name) => `crumbkit/${name}`,
    );
    await drawGrouped(two);
    expect(matrix()).toHaveClass("cs-cols-wide");
    cleanup();
    window.localStorage.clear();
    await drawGrouped(two.slice(0, -1));
    expect(matrix()).toHaveClass("cs-cols-mid");
    cleanup();
    window.localStorage.clear();
    await drawGrouped();
    expect(matrix()).not.toHaveClass("cs-cols-wide");
    expect(matrix()).not.toHaveClass("cs-cols-mid");
    expect(matrix()).not.toHaveClass("cs-cols-narrow");
    cleanup();
    window.localStorage.clear();
    await drawGrouped(OTHERS.slice(1).map((name) => `crumbkit/${name}`));
    expect(matrix()).toHaveClass("cs-cols-narrow");
  });

  it("sets the file and folder names of a member's requirement in the mono face in the group panel", async () => {
    const user = userEvent.setup();
    await drawGrouped();
    const budgets = present(
      within(matrix())
        .getAllByRole("row")
        .find((row) => row.textContent?.startsWith("Documentation budgets")),
    );
    await user.click(present(within(budgets).getAllByRole("button").at(-1)));
    const panel = screen.getByRole("region", { name: /^Documentation budgets for / });
    const names = [...panel.querySelectorAll(".cs-mem p .cs-mono")].map((each) => each.textContent);
    expect(names).toContain("AGENTS.md");
  });

  it("lists the rows that reach one of two repositories by repository, folding small written groups into one item, as artboard 69 does", async () => {
    const two = [...OTHERS, "board", "flightdeck", "crumbkit", "multiverse", "starmap"].map(
      (name) => `crumbkit/${name}`,
    );
    await drawGrouped(two);
    const card = screen.getByRole("region", { name: /^Reach only one of them · 5 rows/ });
    const items = [...card.querySelectorAll(".cs-item")].map((item) => [
      item.firstElementChild?.firstChild?.textContent,
      item.querySelector(".cs-cap")?.textContent,
    ]);
    expect(items).toEqual([
      ["Review audit", "crumbkit/deadband · failing"],
      ["Job control", "crumbkit/deadband · 4 written"],
      ["Lifecycle and Owed obligations", "crumbkit/deadband · 1 and 2 written"],
      ["Command-line output", "crumbkit/flare · 3 written"],
    ]);
  });

  it("gives a phone the shared row count in the heading, group titles alone and one line on the rows left out, as artboard 73 does", async () => {
    const two = [...OTHERS, "board", "flightdeck", "crumbkit", "multiverse", "starmap"].map(
      (name) => `crumbkit/${name}`,
    );
    await drawGrouped(two);
    const card = screen.getByRole("region", { name: /by repository/i });
    expect(card.querySelector("h2 .cs-narrow-only")?.textContent).toBe(
      "By repository · 6 shared rows",
    );
    expect(card.querySelector(".cs-head > .cs-cap")).toHaveClass("cs-wide-only");
    const line = within(card).getByText("5 rows reach only one of them. All rules shows them.");
    expect(line).toHaveClass("cs-narrow-only");
    const written = present(
      within(matrix())
        .getAllByRole("row")
        .find((row) => row.textContent?.startsWith("Publication boundaries")),
    );
    expect(written.querySelector(".cs-ids")).toHaveClass("cs-wide-only");
    const toolchains = present(
      within(matrix())
        .getAllByRole("row")
        .find((row) => row.textContent?.startsWith("Toolchains")),
    );
    expect(toolchains.querySelector(".cs-ids")).not.toHaveClass("cs-wide-only");
    const single = screen.getByRole("region", { name: /^Reach only one of them/ });
    expect(single).toHaveClass("cs-wide-only");
    const orgs = present(matrix().querySelector("tr.cs-orgs") ?? undefined);
    expect([...orgs.children].map((cell) => cell.className)).toEqual(["", "cs-kind", "cs-org"]);
  });

  it("folds the In trial section into one line with its row count and Show", async () => {
    const user = userEvent.setup();
    await drawGrouped();
    const line = present(matrix().querySelector<HTMLElement>("tr.cs-trial") ?? undefined);
    expect(line.textContent).toMatch(/^In trial, warns only · \d+ rows?Show ▸$/);
    expect(matrix().querySelector(".cs-tag-trial")).toBeNull();
    const show = within(line).getByRole("button", { name: "Show ▸" });
    expect(show).toHaveAttribute("aria-expanded", "false");
    await user.click(show);
    expect(show).toHaveAttribute("aria-expanded", "true");
    const count = Number(/· (\d+) rows?/.exec(line.textContent ?? "")?.[1]);
    expect(matrix().querySelectorAll("tr:has(.cs-tag-trial)")).toHaveLength(count);
  });
});

describe("the lists over the repositories the reader keeps", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  /** Draws the sample with `removed` stored as the reader's choice. */
  async function drawWithout(removed: readonly string[]) {
    window.localStorage.setItem(
      "flightdeck.compliance.view.platform-standard",
      JSON.stringify({ v: 1, removed, hidden: [] }),
    );
    return drawAt("#/");
  }

  it("counts only the shown repositories without a current report in that list's heading", async () => {
    await drawWithout(["mobile-app"]);
    expect(
      screen.getByRole("heading", { name: /^Repositories without a current report/ }).textContent,
    ).toBe("Repositories without a current report · 1");
  });

  it("counts every repository without a current report when none is removed", async () => {
    await drawWithout([]);
    expect(
      screen.getByRole("heading", { name: /^Repositories without a current report/ }).textContent,
    ).toBe("Repositories without a current report · 2");
  });

  it("names only the shown repositories in a Failing item that groups several", async () => {
    await drawWithout(["billing-worker"]);
    const failing = screen.getByRole("region", { name: /^Failing · / });
    const item = [...failing.querySelectorAll(".cs-item")].find((each) =>
      each.textContent?.includes("v1 webhook signer"),
    );
    expect(item?.textContent).toMatch(/^payments-api · No service/);
  });

  it("names every repository of a grouped Failing item when none is removed", async () => {
    await drawWithout([]);
    const failing = screen.getByRole("region", { name: /^Failing · / });
    const item = [...failing.querySelectorAll(".cs-item")].find((each) =>
      each.textContent?.includes("v1 webhook signer"),
    );
    expect(item?.textContent).toMatch(/^payments-api, billing-worker · No service/);
  });
});

describe("a grouped Compliance page with the board's own column", () => {
  /** Returns `data` as compliance.json holds it, with its first two counted rows in one group, joined as the build joins a `one_row` group. */
  function grouped(data: ComplianceDocument): unknown {
    const group = "/rules/groups/sample";
    let left = 2;
    const rows = data.rows.map((row) => {
      if (left === 0 || row.source !== "imposed" || row.trial === true || row.section === "written")
        return row;
      left -= 1;
      return { ...row, groups: [group] };
    });
    return boardJson(withJoined([{ group, title: "Sample", by: "one_row" }], { ...data, rows }));
  }

  /** Returns the matrix card's sentences that say a column's report is missing or unreadable. */
  function reportSentences() {
    const card = screen.getByRole("region", { name: /Rules and checks by repository/ });
    return within(card)
      .queryAllByText(/no report was found for it|could not be read/)
      .map((each) => (each.closest(".cs-cap")?.textContent ?? "").replace(/\s+/g, " ").trim());
  }

  it("says the refused board's sentence once, without a degraded line under its repository name", async () => {
    await drawAt("#/", grouped(withFailedBoardFetch(BOARD_COLUMN, sampleDocument())));
    const board = reportSentences().filter(
      (each) => each.includes("This board") || each.includes(BOARD_COLUMN),
    );
    expect(board).toHaveLength(1);
    expect(board[0]).toMatch(/^This board's report could not be read: board::query::timeout\./);
    // A repository that sent no report keeps its degraded line.
    expect(reportSentences().some((each) => each.startsWith("mobile-app"))).toBe(true);
  });

  it("draws the refused board's kept cells with artboard 65's chip of each cell's word", async () => {
    await drawAt("#/", grouped(withFailedBoardFetch(BOARD_COLUMN, sampleDocument())));
    const chips = [...matrix().querySelectorAll("td.cs-boardcol .cs-chip")];
    expect(chips.length).toBeGreaterThan(0);
    for (const chip of chips) {
      expect(chip).toHaveClass("cs-stale");
      expect(chip.textContent).toBe("no report");
    }
  });

  it("says nothing under the matrix about a board with no report and no refused fetch, and the Missing list names it", async () => {
    const failed = withFailedBoardFetch(BOARD_COLUMN, sampleDocument());
    const unread = {
      ...failed,
      repositories: failed.repositories.map((column) =>
        column.name === BOARD_COLUMN ? { ...column, fetch_failure: null } : column,
      ),
    };
    await drawAt("#/", grouped(unread));
    expect(
      reportSentences().filter(
        (each) => each.includes("This board") || each.includes(BOARD_COLUMN),
      ),
    ).toEqual([]);
    const missing = screen.getByRole("region", { name: /Repositories without a current report/ });
    expect(missing).toHaveTextContent("this board");
  });

  it("says nothing about a board whose report was read", async () => {
    await drawAt("#/", grouped(withBoardColumn(BOARD_COLUMN, sampleDocument())));
    expect(
      reportSentences().filter(
        (each) => each.includes("This board") || each.includes(BOARD_COLUMN),
      ),
    ).toEqual([]);
  });
});

describe("the imposed commit's source (artboard 75)", () => {
  /** The words after the commit that say the newest report named it. */
  const NEWEST = "4be19a0, the rules commit of the newest report.";

  it("says the newest report named the commit in the Compliance page's last line", async () => {
    await drawAt("#/", newestCommitSampleJson());
    expect(screen.getByText(/^Built against/)).toHaveTextContent(
      `Built against crumbverse in owner/crumbverse-controls at ${NEWEST} The snapshot is one file`,
    );
  });

  it("says the newest report named the commit under the Rules page's headline", async () => {
    await drawAt("#/rules", newestCommitSampleJson());
    expect(screen.getByText(/^Against crumbverse/)).toHaveTextContent(
      `Against crumbverse in owner/crumbverse-controls at ${NEWEST} Each repository's own main run`,
    );
  });

  it("notes under the Rules page's headline a report that reads an older commit", async () => {
    await drawAt("#/rules", newestCommitSampleJson());
    expect(screen.getByText(/^crumbkit\/starmap drifts in another rule/)).toHaveTextContent(
      "crumbkit/starmap drifts in another rule: it reads an older commit of the imposed set. It keeps this one as the set says.",
    );
  });

  it("notes no report under the Rules page's headline when each reads the imposed commit", async () => {
    await drawAt("#/rules", groupedSampleJson());
    expect(screen.queryByText(/drifts in another rule/)).toBeNull();
  });

  it("prints the line as before when the build was told the commit", async () => {
    await drawAt("#/", groupedSampleJson());
    expect(screen.getByText(/^Built against/)).toHaveTextContent(
      "Built against crumbverse in owner/crumbverse-controls at 4be19a0. The snapshot is one file",
    );
  });
});

describe("a group with suites drawn as one row (artboards 76 and 77)", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  async function drawReviews(json: unknown = reviewsSampleJson()) {
    window.localStorage.setItem(
      `flightdeck.compliance.view.${GROUPED_SET}`,
      JSON.stringify({ v: 1, removed: OTHERS.map((name) => `crumbkit/${name}`), hidden: [] }),
    );
    return drawAt("#/", json);
  }

  /** The matrix row whose name starts with `name`. */
  function rowNamed(name: string) {
    return present(
      within(matrix())
        .getAllByRole("row")
        .find((row) => row.textContent?.startsWith(name)),
    );
  }

  it("draws Tests and reviews among the suites, with each suite's age or no run, and no Review audit row", async () => {
    await drawReviews();
    expect(matrixRowNames().some((name) => name.startsWith("Review audit"))).toBe(false);
    const tests = rowNamed("Tests and reviews");
    expect(tests).toHaveTextContent("3 rules, 6 suites");
    // The Checker cell sets its words in the column's plain face, as
    // "version" and "written" are, and not as a suite's pattern.
    const kind = present(tests.querySelector("td.cs-kind") ?? undefined);
    expect(kind).toHaveTextContent("suite, written");
    expect(kind.querySelector(".cs-mono")).toBeNull();
    const cells = [...tests.querySelectorAll("td.cs-r")].map((cell) => cell.textContent);
    expect(cells).toEqual([
      "staleno run",
      "staleno run",
      "failing14 d",
      "failing18 d",
      "failing13 d",
      "staleno run",
      "2 written",
    ]);
  });

  it("lists the failing review suite first in the group panel, with its title and the Failing list's sentence", async () => {
    const user = userEvent.setup();
    await drawReviews(panelSampleJson());
    const tests = rowNamed("Tests and reviews");
    await user.click(present(within(tests).getAllByRole("button")[3]));
    const panel = screen.getByRole("region", { name: "Tests and reviews for crumbkit/deadband" });
    expect(panel).toHaveTextContent("1 of 2 members that reach deadband fails");
    const first = present([...panel.querySelectorAll(".cs-mem")][0]);
    expect(first).toHaveTextContent("/suites/deadband-review");
    expect(first).toHaveTextContent("Review audit");
    expect(first).toHaveTextContent(
      "The run at 5c02e7b, 18 days ago, failed 1 case: boundary-typing.",
    );
    expect(panel).toHaveTextContent(
      "2 members do not reach crumbkit/deadband: board/record-paths, hangar/full-audit-before-release.",
    );
  });
});
