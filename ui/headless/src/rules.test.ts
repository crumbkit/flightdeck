import { describe, expect, it } from "vitest";
import { CHECKERS, rulesAddress, rulesView } from "./rules.ts";
import {
  branchRun,
  fixtureDocument,
  withColumn,
  withFacts,
  withoutRepository,
  withPassing,
  withPins,
  withRow,
  withStaleReport,
  withSupersededReport,
} from "./testDocuments.ts";

const all = rulesAddress.parse("");

describe("rulesView of the fixture (artboards 52 and 53)", () => {
  const view = rulesView(fixtureDocument(), all);

  it("says how many rules reach how many repositories, and how many fail", () => {
    expect(view.headline).toBe("14 rules reach 4 repositories, and 7 of them fail");
  });

  it("counts the rules in each tile", () => {
    expect(view.tiles.map((tile) => [tile.label, tile.count])).toEqual([
      ["Failing", 7],
      ["Stale", 0],
      ["Current", 0],
      ["Stated, not measured", 6],
    ]);
  });

  it("sorts the rules failing first, then by checker, then the rule that reaches more repositories first", () => {
    expect(view.rules.map((rule) => [rule.id, rule.word])).toEqual([
      ["/rules/rust/file-size", "failing"],
      ["/rules/toolchains/rust", "failing"],
      ["/rules/rust/no-serve-all", "failing"],
      ["/rules/privacy/owner-name", "failing"],
      ["/rules/docs/tree", "failing"],
      ["/rules/docs/reference", "failing"],
      ["/rules/payments/v1-signer", "failing"],
      ["/rules/writing/plain", "not readable"],
      ["/rules/privacy/customer-names", "stated"],
      ["/rules/writing/plain-pr", "stated"],
      ["/rules/rust/docs", "stated"],
      ["/rules/rust/server", "stated"],
      ["/rules/app/handlers", "stated"],
      ["/rules/payments/v1-signer-owed", "stated"],
    ]);
  });

  it("captions each rule with its first failure or what makes it stated", () => {
    const caption = (id: string) => view.rules.find((rule) => rule.id === id)?.caption;
    expect(caption("/rules/rust/file-size")).toBe("owner/api: 1 file over");
    expect(caption("/rules/toolchains/rust")).toBe("owner/api pins 1.90.0");
    expect(caption("/rules/payments/v1-signer")).toBe("owner/app: 2 left");
    expect(caption("/rules/rust/server")).toBe("judged by an audit");
    expect(caption("/rules/writing/plain")).toBe("board::ref::dangling");
  });

  it("names the repositories a rule reaches", () => {
    const reach = (id: string) => view.rules.find((rule) => rule.id === id)?.repositories;
    expect(reach("/rules/rust/file-size")).toBe("all 3 with a report");
    expect(reach("/rules/app/handlers")).toBe("owner/app");
  });

  it("lists each repository's report, its drift and the rules it adds", () => {
    expect(
      view.reports.map((report) => [
        report.name,
        report.word,
        report.drift,
        report.driftItems,
        report.adds,
      ]),
    ).toEqual([
      [
        "owner/app",
        "current",
        "drifts",
        ["Overrides /rules/rust/server: requirement", "Lacks /rules/go/vet"],
        ["/rules/app/handlers"],
      ],
      [
        "owner/api",
        "current",
        "drifts",
        ["Lacks /rules/go/vet", "Lacks /rules/payments/v1-signer-owed"],
        [],
      ],
      [
        "owner/ci",
        "current",
        "drifts",
        ["Lacks /rules/go/vet", "Lacks /rules/payments/v1-signer-owed"],
        [],
      ],
      ["owner/gone", "no report", "unknown", [], null],
    ]);
    expect(view.reports[2]).toMatchObject({
      run: "run #7",
      commit: "cc4f451",
      age: "1 h",
      rules: 12,
    });
    expect(view.reports[3]?.note).toBe("No report, so its drift is unknown.");
  });

  it("sums the imposed set and how many repositories drift from it", () => {
    expect(view.imposed).toMatchObject({ name: "controls", count: 13, drifting: 3 });
    expect(view.imposed.toggle).toBe("Show the 13 imposed rules");
    expect(view.reportsCurrent).toBe(3);
  });

  it("counts the rules by the checkers the Rules artboard lists and the doc-tree, exists and contains checkers v3 measures, by when an agent is shown them and by kind", () => {
    expect(CHECKERS).toEqual([
      "budget",
      "version",
      "pattern",
      "tree",
      "exists",
      "contains",
      "judged",
      "written",
    ]);
    expect(view.checkers.map((entry) => [entry.key, entry.label, entry.count])).toEqual([
      ["budget", "budget", 1],
      ["version", "version", 1],
      ["pattern", "pattern", 3],
      ["tree", "doc tree", 1],
      ["exists", "exists", 1],
      ["judged", "judged", 2],
      ["written", "written", 4],
    ]);
    expect(view.checkers.reduce((sum, entry) => sum + entry.count, 0)).toBe(view.total - 1);
    expect(view.shown.map((entry) => [entry.key, entry.count])).toEqual([
      ["start", 1],
      ["edit", 10],
      ["failing", 3],
    ]);
    expect(view.kinds.map((entry) => [entry.key, entry.count])).toEqual([
      ["standing", 13],
      ["obligation", 1],
    ]);
  });
});

describe("rulesView of a document with a contains rule", () => {
  /** The fixture with a contains rule beside its exists rule. */
  function withContains() {
    const document = fixtureDocument();
    const exists = document.rows.find((row) => row.id === "/rules/docs/reference");
    if (exists === undefined) throw new Error("the fixture has no exists rule");
    const contains = {
      ...exists,
      id: "/rules/docs/sections",
      requirement: "Each README has the sections the pattern file names",
      checker: { check: "contains", file: "/patterns/sections.txt", each: true },
    };
    return { ...document, rows: [...document.rows, contains] };
  }

  it("counts it under a contains checker, so the Checkers card counts every rule but the zero rule", () => {
    const view = rulesView(withContains(), all);
    expect(view.checkers.find((entry) => entry.key === "contains")).toMatchObject({
      label: "contains",
      count: 1,
      meaning: "Files at the rule's paths hold each expression it asks for",
    });
    expect(view.checkers.reduce((sum, entry) => sum + entry.count, 0)).toBe(view.total - 1);
  });

  it("keeps it alone under the contains chip, beside the fixture with no contains rule", () => {
    const address = rulesAddress.parse("?checker=contains");
    expect(rulesView(withContains(), address).rules.map((rule) => rule.id)).toEqual([
      "/rules/docs/sections",
    ]);
    expect(rulesView(fixtureDocument(), address).rules).toEqual([]);
  });
});

describe("rulesView's filters and sort, held in the address", () => {
  it("keeps only the rules of the chosen checker and state", () => {
    const view = rulesView(fixtureDocument(), rulesAddress.parse("?checker=written"));
    expect(view.rules.map((rule) => rule.id)).toEqual([
      "/rules/rust/docs",
      "/rules/rust/server",
      "/rules/app/handlers",
      "/rules/payments/v1-signer-owed",
    ]);
    const notCurrent = rulesView(
      fixtureDocument(),
      rulesAddress.parse("?state=not_current&shown=edit"),
    );
    expect(notCurrent.rules.map((rule) => rule.id)).toEqual([
      "/rules/rust/no-serve-all",
      "/rules/privacy/owner-name",
      "/rules/docs/tree",
      "/rules/docs/reference",
      "/rules/writing/plain",
    ]);
    expect(rulesAddress.parse("?checker=zero").checker).toBe("all");
    const tree = rulesView(fixtureDocument(), rulesAddress.parse("?checker=tree"));
    expect(tree.rules.map((rule) => rule.id)).toEqual(["/rules/docs/tree"]);
    const exists = rulesView(fixtureDocument(), rulesAddress.parse("?checker=exists"));
    expect(exists.rules.map((rule) => rule.id)).toEqual(["/rules/docs/reference"]);
  });

  it("names what a pattern rule quotes beside its checker", () => {
    const document = fixtureDocument();
    const rows = document.rows.map((row) =>
      row.id === "/rules/rust/server"
        ? {
            ...row,
            checker: { check: "pattern", file: "/rules/rust/server.patterns", quote: "match-only" },
          }
        : row,
    );
    const rule = rulesView({ ...document, rows }, all).rules.find(
      (each) => each.id === "/rules/rust/server",
    );
    expect(rule?.checker).toBe("pattern · match-only");
  });

  it("sorts by name when asked, in either direction", () => {
    const view = rulesView(
      fixtureDocument(),
      rulesAddress.parse("?sort=rule&direction=descending"),
    );
    expect(view.rules[0]?.name).toBe("Write the README plainly");
    expect(view.sort).toEqual({ key: "rule", direction: "descending" });
  });

  it("writes only what differs from the defaults", () => {
    expect(rulesAddress.format({ ...all, kind: "obligation" })).toBe("?kind=obligation");
    expect(rulesAddress.format(all)).toBe("");
  });

  it("keeps a failing rule failing when another repository's report is stale", () => {
    const view = rulesView(withStaleReport("owner/ci", 9), all);
    expect(view.rules.find((rule) => rule.id === "/rules/rust/file-size")?.word).toBe("failing");
    expect(view.reports[2]?.word).toBe("stale");
  });

  it("reads a rule that passes everywhere but a stale report as stale, and counts it in the Stale tile", () => {
    const passing = withPassing("owner/api", "/rules/rust/file-size");
    const view = rulesView(withStaleReport("owner/ci", 9, passing), all);
    const size = view.rules.find((rule) => rule.id === "/rules/rust/file-size");
    expect(size?.word).toBe("stale");
    expect(size?.caption).toBe("owner/ci report is 9 d old");
    expect(view.tiles.find((tile) => tile.key === "stale")?.count).toBe(1);
  });

  it("reads a rule by its readable reports alone, so a repository with no report leaves it current", () => {
    const passing = withPassing("owner/api", "/rules/rust/file-size");
    const view = rulesView(passing, all);
    const size = view.rules.find((rule) => rule.id === "/rules/rust/file-size");
    expect(size?.word).toBe("current");
    expect(size?.reached).not.toContain("owner/gone");
  });

  it("says that a rule is stale when a repository it reaches has a stale report or none, that an unreadable rule is in no tile, and which rules v3 measures", () => {
    expect(rulesView(fixtureDocument(), all).note).toBe(
      "A measured rule fails when any repository's report fails it, and is stale when a repository it reaches has a stale report or none. A rule a report could not read is in no tile. Budget, version, pattern, doc-tree, exists and contains rules from a rules/report/v3 report that reach a file are measured. Judged and written rules, and a pattern rule applied only to a body, are stated: a report lists them and measures nothing.",
    );
  });
});

describe("rulesView of a document with the fetch's runs (artboards 52 and 53)", () => {
  const DAY = 86_400;

  it("gives a stale report's source run the sentence of its job's interval and its newest run's age", () => {
    const stale = withStaleReport("owner/ci", 9);
    const document = withColumn(
      "owner/ci",
      { every_hours: 24, newest_run: branchRun("owner/ci", 7, 9 * DAY + 60, true, stale) },
      stale,
    );
    const ci = rulesView(document, all).reports[2];
    expect(ci).toMatchObject({ run: "run #7", branch: "main" });
    expect(ci?.runNote).toBe("Its controls job runs daily, and the newest main run is 9 days old.");
    expect(ci?.sentence).toBe(ci?.runNote);
    const unpaced = withColumn("owner/ci", { every_hours: null }, document);
    expect(rulesView(unpaced, all).reports[2]?.runNote).toBe("The newest main run is 9 days old.");
  });

  it("names the newest run, its commit and the earlier report's rules of a repository whose newest run uploaded none", () => {
    const document = withSupersededReport("owner/app");
    const app = rulesView(document, all).reports[0];
    expect(app).toMatchObject({
      run: "run #12",
      commit: "0012e19",
      age: null,
      rules: 15,
      word: "no report",
      runUrl: "https://github.com/owner/app/actions/runs/9012",
      runNote: "finished without uploading a controls report",
      sentence: "Main run #12 finished without uploading a controls report.",
    });
  });

  it("reads a rule that only a repository with an earlier report reaches as stale, because it sent no report", () => {
    const alone = withoutRepository("owner/ci", withoutRepository("owner/api"));
    const view = rulesView(withSupersededReport("owner/app", alone), all);
    const size = view.rules.find((rule) => rule.id === "/rules/rust/file-size");
    expect(size).toMatchObject({
      word: "stale",
      caption: "owner/app sent no report",
      reached: ["owner/app"],
    });
    expect(view.rules.find((rule) => rule.id === "/rules/rust/server")?.word).toBe("stated");
  });
});

describe("rulesView's captions from a rules/report/v3 report (artboard 52)", () => {
  const captionOf = (document: ReturnType<typeof fixtureDocument>, id: string) =>
    rulesView(document, all).rules.find((rule) => rule.id === id)?.caption;
  const rust = "/rules/toolchains/rust";

  it("names the version a current version rule's repositories pin", () => {
    const passing = withPins("owner/api", rust, ["1.100.0"], withPassing("owner/api", rust));
    expect(captionOf(passing, rust)).toBe("pins 1.100.0");
  });

  it("names the oldest of several pinned versions, by number, and how many more there are", () => {
    const passing = withPassing("owner/api", rust);
    expect(captionOf(passing, rust)).toBe("pins 1.90.0 and 1 more");
    const three = withPins("owner/ci", rust, ["1.99.1", "1.100.0"], passing);
    expect(captionOf(three, rust)).toBe("pins 1.90.0 and 2 more");
  });

  it("gives a current version rule no caption when a report left pins out of its list, beside a twin that left none out", () => {
    const passing = withPassing("owner/api", rust);
    const omitted = (count: number) =>
      withFacts(
        "owner/app",
        rust,
        (facts) => ({ ...facts, omitted: { ...facts.omitted, pins: count } }),
        passing,
      );
    expect(captionOf(omitted(0), rust)).toBe("pins 1.90.0 and 1 more");
    expect(captionOf(omitted(3), rust)).toBeNull();
  });

  it("gives a current version rule no caption when no report lists its pins", () => {
    const passing = withPassing("owner/api", rust);
    const unpinned = ["owner/app", "owner/api", "owner/ci"].reduce(
      (document, repository) => withPins(repository, rust, [], document),
      passing,
    );
    expect(captionOf(unpinned, rust)).toBeNull();
  });

  it("says a pattern or judged rule whose only target is a body is applied to the body", () => {
    const document = fixtureDocument();
    expect(captionOf(document, "/rules/privacy/customer-names")).toBe(
      "applied when a body is evaluated",
    );
    expect(captionOf(document, "/rules/writing/plain-pr")).toBe(
      "a model reads the body against the rubric",
    );
  });

  it("says a pattern or judged rule with a file target, or with no targets, is applied to a file or the text", () => {
    const pattern = "/rules/privacy/customer-names";
    const judged = "/rules/writing/plain-pr";
    for (const targets of [
      null,
      undefined,
      ["file" as const],
      ["file" as const, "body" as const],
    ]) {
      const document = withRow(judged, { targets }, withRow(pattern, { targets }));
      expect(captionOf(document, pattern)).toBe("applied when a file is evaluated");
      expect(captionOf(document, judged)).toBe("a model reads the text against the rubric");
    }
  });

  it("reads an unknown target as no body", () => {
    const pattern = "/rules/privacy/customer-names";
    const document = withRow(pattern, { targets: ["unknown"] });
    expect(captionOf(document, pattern)).toBe("applied when a file is evaluated");
  });

  it("names the suite whose audit judges a written rule, or says an audit judges it", () => {
    expect(captionOf(fixtureDocument(), "/rules/rust/docs")).toBe("judged by the review audit");
    const named = withRow("/rules/rust/docs", { judged_by: "/suites/board-review" });
    expect(captionOf(named, "/rules/rust/docs")).toBe("judged by the board-review audit");
    const none = withRow("/rules/rust/docs", { judged_by: null });
    expect(captionOf(none, "/rules/rust/docs")).toBe("judged by an audit");
  });

  it("names the pull request, review or decision that left an obligation owed", () => {
    const owed = "/rules/payments/v1-signer-owed";
    expect(captionOf(fixtureDocument(), owed)).toBe("owed by pull request #1460");
    const by = (type: string | null) =>
      withRow(owed, { owed_by: { ref: "/somewhere", type, number: null, url: null } });
    expect(captionOf(by("review/report/v1"), owed)).toBe("owed by a review");
    expect(captionOf(by("plans/decision/v1"), owed)).toBe("owed by a decision");
    expect(captionOf(by(null), owed)).toBe("owed by a landed change");
    expect(captionOf(by("github/pull/v1"), owed)).toBe("owed by a landed change");
    expect(captionOf(withRow(owed, { owed_by: null }), owed)).toBe("owed by a landed change");
  });
});

describe("rulesView's drift notes (artboard 75)", () => {
  it("notes each report that reads an older commit of the imposed set", () => {
    const document = fixtureDocument();
    const behind = {
      ...document,
      repositories: document.repositories.map((column, index) =>
        index === 1 && column.drift !== null
          ? { ...column, drift: { ...column.drift, behind: true } }
          : column,
      ),
    };
    expect(rulesView(behind, rulesAddress.parse("")).commitNotes).toEqual([
      "owner/api drifts in another rule: it reads an older commit of the imposed set. It keeps this one as the set says.",
    ]);
  });

  it("notes none when every report reads the imposed commit", () => {
    expect(rulesView(fixtureDocument(), rulesAddress.parse("")).commitNotes).toEqual([]);
  });
});
