// The captions, sentences and key of the rules that rules/report/v3
// measures: pattern, tree, exists and contains rules (artboard 72).
import { describe, expect, it } from "vitest";
import { cellCaption, failureDetail, failurePhrase, measuredText } from "./cells.ts";
import { captionKey, complianceView } from "./compliance.ts";
import type { Cell, RepositoryColumn, Row, RuleFacts } from "./document.ts";
import { findingMeaning } from "./findings.ts";
import { fixtureDocument, withJoined } from "./testDocuments.ts";
import { checkerWord } from "./words.ts";

const empty: RuleFacts = {
  used: null,
  max: null,
  files: [],
  over: [],
  behind: [],
  pins: [],
  findings: [],
  over_level: [],
  too_deep: [],
  unreached: [],
  broken_links: [],
  missing: [],
  lacking: [],
  omitted: {
    files: 0,
    over: 0,
    behind: 0,
    pins: 0,
    findings: 0,
    over_level: 0,
    too_deep: 0,
    unreached: 0,
    broken_links: 0,
    lacking: 0,
  },
  zero: null,
};

/** A measured imposed rule with `checker`. */
function ruleWith(checker: Record<string, unknown>): Row {
  return {
    id: "/rules/docs/rule",
    section: "measured",
    source: "imposed",
    requirement: "A docs rule.",
    purpose: null,
    kind: "standing",
    show: "failing",
    checker,
    groups: [],
    cases: null,
    cells: [],
  };
}

/** A failing cell of `result` with `facts` over the empty facts. */
function failing(result: Cell["result"], facts: Partial<RuleFacts>): Cell {
  return {
    repository: "crumbkit/starmap",
    state: "failing",
    code: null,
    result,
    facts: { ...empty, ...facts },
    run: null,
    age_s: null,
  };
}

const first = fixtureDocument().repositories[0];
if (first === undefined) throw new Error("the fixture has no repository");
const column: RepositoryColumn = first;

const MATCH_ONLY = ruleWith({ check: "pattern", file: "/patterns/owner.txt", quote: "match-only" });
const QUOTES = ruleWith({ check: "pattern", file: "/patterns/lines.txt", quote: "pattern" });
const TREE = ruleWith({
  check: "tree",
  unit: "words",
  levels: [400, 800, 1600, 3200],
  links: true,
});
const EXISTS = ruleWith({ check: "exists" });
const CONTAINS = ruleWith({ check: "contains", file: "/patterns/sections.txt", each: true });

describe("a failing v3 cell's caption says what failed (artboard 72)", () => {
  it("counts a pattern rule's matches, with those the report left out", () => {
    const one = failing("matched", { findings: [{ file: "/src/pages.rs", line: 12, text: null }] });
    expect(cellCaption(MATCH_ONLY, one, column)).toBe("1 match");
    const two = failing("matched", {
      findings: [{ file: "/docs/architecture.md", line: 41, text: "src/main.rs:273" }],
      omitted: { ...empty.omitted, findings: 1 },
    });
    expect(cellCaption(QUOTES, two, column)).toBe("2 matches");
  });

  it("says missing for an exists rule that found no file", () => {
    expect(
      cellCaption(EXISTS, failing("missing", { missing: ["crumbkit/crumbkit"] }), column),
    ).toBe("missing");
  });

  it("counts a tree rule's unlinked docs, its docs over their level and its docs too deep", () => {
    const unlinked = failing("unlinked", {
      unreached: ["/docs/README.md", "/docs/a.md", "/docs/b.md"],
    });
    expect(cellCaption(TREE, unlinked, column)).toBe("3 unlinked");
    const overLevel = failing("over", {
      over_level: [{ file: "/docs/architecture.md", level: 2, used: 912, max: 800 }],
    });
    expect(cellCaption(TREE, overLevel, column)).toBe("1 over level");
    const tooDeep = failing("over", {
      too_deep: [{ file: "/docs/architecture/performance/warm/decisions.md", level: 5 }],
    });
    expect(cellCaption(TREE, tooDeep, column)).toBe("1 too deep");
  });

  it("counts every kind of problem a tree rule reports in one caption, beside a twin with one kind", () => {
    const all = failing("over", {
      over_level: [{ file: "/docs/big.md", level: 2, used: 22, max: 20 }],
      too_deep: [{ file: "/docs/a/b/c/deep.md", level: 5 }],
      unreached: ["/docs/big.md", "/docs/orphan.md"],
    });
    expect(cellCaption(TREE, all, column)).toBe("1 over level, 1 too deep, 2 unlinked");
    const one = failing("over", {
      too_deep: [{ file: "/docs/a/b/c/deep.md", level: 5 }],
    });
    expect(cellCaption(TREE, one, column)).toBe("1 too deep");
  });

  it("counts a contains rule's lacking expressions", () => {
    const lacking = failing("lacking", {
      lacking: [{ line: 2, files: ["/README.md"], omitted: 0 }],
    });
    expect(cellCaption(CONTAINS, lacking, column)).toBe("1 lacking");
  });

  it("gives a current v3 cell no caption, beside its failing twin", () => {
    const current = { ...failing("within", {}), state: "current" as const };
    expect(cellCaption(EXISTS, current, column)).toBeNull();
    expect(cellCaption(EXISTS, failing("missing", {}), column)).toBe("missing");
  });
});

describe("a failing v3 cell's sentence, as the Failing and Trial lists give it (artboard 72)", () => {
  it("names a match-only pattern's file and line and never its text", () => {
    const cell = failing("matched", {
      findings: [{ file: "/src/pages.rs", line: 12, text: null }],
    });
    expect(failureDetail(MATCH_ONLY, cell)).toBe(
      "src/pages.rs line 12. The rule quotes match-only, which hides only its expression, and this page shows matched text only for a rule that quotes pattern.",
    );
  });

  it("names a pattern's first match with its text when the rule quotes pattern, and counts the rest", () => {
    const cell = failing("matched", {
      findings: [
        { file: "/docs/architecture.md", line: 41, text: "src/main.rs:273" },
        { file: "/docs/sync.md", line: 9, text: "src/sync.rs:12" },
      ],
    });
    expect(failurePhrase(QUOTES, cell)).toEqual([
      { mono: "docs/architecture.md" },
      " line 41: ",
      { code: "src/main.rs:273" },
      ", and 1 more match.",
    ]);
  });

  it("says an exists rule found no file at the paths it looks for, or at any path when the report names none", () => {
    const cell = failing("missing", { missing: ["crumbkit/crumbkit"] });
    expect(
      failureDetail({ ...EXISTS, paths: ["crates/cargo-crumbkit/docs/commands.md"] }, cell),
    ).toBe("No file at crates/cargo-crumbkit/docs/commands.md.");
    expect(failureDetail(EXISTS, cell)).toBe("No file at any path the rule looks for.");
  });

  it("names a doc over its level's budget with its level and the budget", () => {
    const cell = failing("over", {
      over_level: [{ file: "/docs/architecture.md", level: 2, used: 912, max: 800 }],
    });
    expect(failureDetail(TREE, cell)).toBe(
      "docs/architecture.md is a level 2 doc, over the 800 words level 2 allows.",
    );
  });

  it("names a doc too deep with its level and the tree's last level", () => {
    const cell = failing("over", {
      too_deep: [{ file: "/docs/architecture/performance/warm/decisions.md", level: 5 }],
    });
    expect(failureDetail(TREE, cell)).toBe(
      "docs/architecture/performance/warm/decisions.md is at level 5, and the tree stops at level 4.",
    );
  });

  it("counts the unlinked docs and names the first, or names the one", () => {
    const three = failing("unlinked", {
      unreached: ["/docs/README.md", "/docs/a.md", "/docs/b.md"],
    });
    expect(failureDetail(TREE, three)).toBe(
      "3 docs are not linked from the tree. The first is docs/README.md.",
    );
    const one = failing("unlinked", { unreached: ["/docs/orphan.md"] });
    expect(failureDetail(TREE, one)).toBe("docs/orphan.md is not linked from the tree.");
  });

  it("names a broken link when a tree rule found no unlinked doc", () => {
    const cell = failing("unlinked", {
      broken_links: [{ file: "/DOCS.md", line: 3, target: "docs/gone.md" }],
    });
    expect(failureDetail(TREE, cell)).toBe(
      "DOCS.md line 3 links to docs/gone.md, which is missing.",
    );
  });

  it("names what a contains rule's files lack by the expression's line", () => {
    const each = failing("lacking", { lacking: [{ line: 2, files: ["/README.md"], omitted: 0 }] });
    expect(failureDetail(CONTAINS, each)).toBe(
      "README.md lacks the expression on line 2 of the rule's pattern file.",
    );
    const some = failing("lacking", { lacking: [{ line: 3, files: [], omitted: 0 }] });
    expect(failureDetail(CONTAINS, some)).toBe(
      "No file holds the expression on line 3 of the rule's pattern file.",
    );
  });
});

describe("what a repository's page shows a v3 rule measured", () => {
  it("names a pattern's matches, a tree's findings and an exists rule's result", () => {
    const matched = failing("matched", {
      findings: [{ file: "/src/main.rs", line: 1, text: null }],
    });
    expect(measuredText(MATCH_ONLY, matched)).toBe("1 match: src/main.rs line 1");
    const within = { ...failing("within", {}), state: "current" as const };
    expect(measuredText(MATCH_ONLY, within)).toBe("no match");
    const over = failing("over", {
      over_level: [{ file: "/docs/big.md", level: 2, used: 22, max: 20 }],
      too_deep: [{ file: "/docs/a/b/c/deep.md", level: 5 }],
      unreached: ["/docs/big.md"],
    });
    expect(measuredText(TREE, over)).toBe("1 over level, 1 too deep, 1 unlinked");
    expect(measuredText(TREE, within)).toBe("every doc within its level");
    expect(measuredText(EXISTS, failing("missing", {}))).toBe("missing");
    expect(measuredText(EXISTS, within)).toBe("found");
  });
});

describe("what a repository's page shows a v3 rule whose result it cannot read", () => {
  const unknown = { ...failing("unknown", {}), state: "not_readable" as const };

  it("never says a rule passed when its result is one this build does not know", () => {
    for (const row of [MATCH_ONLY, TREE, EXISTS, CONTAINS]) {
      expect(measuredText(row, unknown)).toBe("not readable: a result this build does not know");
    }
  });

  it("never says a rule passed when its result does not belong to its checker", () => {
    const behind = { ...failing("behind", {}), state: "not_readable" as const };
    expect(measuredText(EXISTS, behind)).toBe("not readable: result behind");
    expect(measuredText(TREE, { ...behind, result: "missing" })).toBe(
      "not readable: result missing",
    );
  });

  it("says written for a v2 report's pattern rule, which Board 0.1.9 and earlier list and do not measure", () => {
    // A v3 report beside it measures the rule, so the row sits with the
    // measured rules; the v2 cell reads as Flightdeck 0.5 drew it.
    const written = { ...failing("written", {}), state: "written" as const };
    expect(measuredText(MATCH_ONLY, written)).toBe("written");
    expect(measuredText(QUOTES, written)).toBe("written");
  });

  it("still says what a within result found, beside the twins it cannot read", () => {
    const within = { ...failing("within", {}), state: "current" as const };
    expect(measuredText(EXISTS, within)).toBe("found");
    expect(measuredText(CONTAINS, within)).toBe("every expression found");
    expect(measuredText(MATCH_ONLY, within)).toBe("no match");
    expect(measuredText(TREE, within)).toBe("every doc within its level");
  });
});

describe("what a repository's page shows a budget, version or zero rule whose result it cannot read", () => {
  const VERSION = ruleWith({ check: "version", at_least: "1.99" });
  const BUDGET = ruleWith({ check: "budget", unit: "words", max: 100 });
  const ZERO = ruleWith({ check: "zero", measures: ["remaining"], within_days: 7 });
  const facts: Partial<RuleFacts> = {
    files: ["/rust-toolchain.toml"],
    used: 40,
    max: 100,
    zero: { suite: "/suites/x", run: "/suites/x/runs/1", age_s: 3600, measures: { remaining: 0 } },
  };

  it("never says such a rule is met when its result is one this build does not know", () => {
    const unknown = { ...failing("unknown", facts), state: "not_readable" as const };
    for (const row of [VERSION, BUDGET, ZERO]) {
      expect(measuredText(row, unknown)).toBe("not readable: a result this build does not know");
    }
  });

  it("still says what a version rule within its minimum pins, beside its unknown twin", () => {
    const within = { ...failing("within", facts), state: "current" as const };
    expect(measuredText(VERSION, within)).toBe("rust-toolchain.toml pins at least 1.99");
  });
});

describe("the checker words of a v3 rule", () => {
  it("names a match-only pattern, a doc tree, an exists rule and a contains rule", () => {
    expect(checkerWord(MATCH_ONLY.checker, false)).toBe("pattern · match-only");
    expect(checkerWord(QUOTES.checker, false)).toBe("pattern");
    expect(checkerWord(TREE.checker, false)).toBe("doc tree");
    expect(checkerWord(EXISTS.checker, false)).toBe("exists");
    expect(checkerWord(CONTAINS.checker, false)).toBe("contains");
  });
});

describe("the key under the matrix (artboard 72)", () => {
  it("explains each v3 caption the matrix draws, in the artboard's order, labelled as the first cell draws it", () => {
    const view = complianceView(fixtureDocument(), { show: "every" });
    expect(captionKey(view).map((entry) => entry.caption)).toEqual([
      "2 matches",
      "missing",
      "2 unlinked",
      "1 over level",
      "1 too deep",
    ]);
    expect(captionKey(view)[1]?.meaning).toBe(
      "An exists rule found no file at any path it looks for.",
    );
  });

  it("names a contains rule in the missing entry when the first missing cell is a contains rule's, and an exists rule otherwise", () => {
    const contains = { ...CONTAINS, checker: { ...CONTAINS.checker } };
    expect(findingMeaning("missing", contains)).toBe(
      "A contains rule found no file at any path it looks for.",
    );
    expect(findingMeaning("missing", EXISTS)).toBe(
      "An exists rule found no file at any path it looks for.",
    );
  });

  it("keeps the captions of a doc-tree rule drawn inside a joined row", () => {
    const plain = fixtureDocument();
    const docs = "/rules/groups/docs";
    const grouped = {
      ...plain,
      rows: plain.rows.map((row) =>
        row.id === "/rules/docs/tree" || row.id === "/rules/rust/file-size"
          ? { ...row, groups: [...row.groups, docs] }
          : row,
      ),
    };
    const joined = withJoined([{ group: docs, title: "Docs", by: "one_row" }], grouped);
    const before = captionKey(complianceView(plain, { show: "every" }));
    const after = captionKey(complianceView(joined, { show: "every" }));
    expect(after.map((entry) => entry.caption)).toEqual(before.map((entry) => entry.caption));
    expect(after.map((entry) => entry.meaning)).toEqual(before.map((entry) => entry.meaning));
  });

  it("is empty for a matrix with no v3 caption, beside the fixture's twin that has them", () => {
    const document = fixtureDocument();
    const rows = document.rows.filter(
      (row) => !["pattern", "tree", "exists"].includes(String(row.checker?.check)),
    );
    const view = complianceView({ ...document, rows }, { show: "every" });
    expect(captionKey(view)).toEqual([]);
    expect(captionKey(complianceView(document, { show: "every" }))).not.toEqual([]);
  });
});
