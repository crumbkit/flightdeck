import { describe, expect, it } from "vitest";
import { complianceAddress, complianceView } from "./compliance.ts";
import type { ComplianceDocument } from "./document.ts";
import { memberDetail, membersLine, notReaching } from "./joined.ts";
import { matrixRows } from "./matrix.ts";
import {
  fixtureDocument,
  withJoined,
  withStaleReport,
  withSuiteWithoutRun,
} from "./testDocuments.ts";

const RUST = { group: "/rules/groups/rust", title: "Rust", by: "one_row" } as const;
const SERVER = { group: "/rules/groups/server", title: "Server", by: "written" } as const;

describe("a group the config draws as one row (artboard 66)", () => {
  const document = withJoined([RUST]);
  const rows = matrixRows(document);
  const rust = rows.find((row) => row.key === "joined /rules/groups/rust");

  it("draws one row titled by the group, with its members' short names under it", () => {
    expect(rust?.name).toBe("Rust");
    expect(rust?.ids).toBe("5 rules · docs, file-size, no-serve-all, …");
    expect(rust?.section).toBe("measured");
  });

  it("leaves out the member rows it stands for and keeps the rest", () => {
    const keys = rows.map((row) => row.key);
    expect(keys).not.toContain("/rules/rust/file-size imposed");
    expect(keys).not.toContain("/rules/rust/server imposed");
    expect(keys).toContain("/rules/rust/server repository");
    expect(keys).toContain("/rules/docs/tree imposed");
  });

  it("shows each repository's own value under the chip, a failing value in the failing colour", () => {
    expect(rust?.cells[0]?.word).toBe("current");
    expect(rust?.cells[0]?.values).toEqual([{ text: "13 / 60", bad: false }]);
    expect(rust?.cells[1]?.word).toBe("failing");
    expect(rust?.cells[1]?.values).toEqual([{ text: "67 / 60", bad: true }]);
  });

  it("lists every member's value, each named, when the matrix is wide enough", () => {
    const wide = rust?.cells[1]?.wide ?? [];
    expect(wide[0]).toEqual({ text: "file-size 67 / 60", bad: true });
    expect(wide).toContainEqual({ text: "rust 1.90.0", bad: true });
    expect(rust?.cells[0]?.wide).toContainEqual({ text: "rust 1.100.0", bad: false });
  });

  it("says the no-report column's cell as that column says it", () => {
    expect(rust?.cells[3]?.word).toBe("no report");
  });

  it("keeps a row per member rule in the Failing list", () => {
    const view = complianceView(document, complianceAddress.parse(""));
    const names = view.failing.items.map((item) => item.rule);
    expect(names).toContain("/rules/rust/file-size");
    expect(names).toContain("/rules/toolchains/rust");
  });
});

describe("written rules drawn one row per group (artboard 66)", () => {
  const rows = matrixRows(withJoined([SERVER]));
  const server = rows.find((row) => row.key === "joined /rules/groups/server");

  it("counts the group's rules that reach each repository in the chip", () => {
    expect(server?.section).toBe("written");
    expect(server?.cells[0]?.word).toBe("2 written");
    expect(server?.cells[1]?.word).toBe("1 written");
    expect(server?.checker).toBe("written");
  });

  it("names how many of them are owed obligations", () => {
    expect(server?.cells[0]?.values).toEqual([{ text: "1 owed", bad: false }]);
  });
});

describe("a document whose config joins no group", () => {
  it("draws each rule in a row of its own, as before", () => {
    const rows = matrixRows(fixtureDocument());
    expect(rows.some((row) => row.joined !== null)).toBe(false);
    expect(rows.map((row) => row.key)).toContain("/rules/rust/file-size imposed");
  });
});

describe("the group panel's member values (artboard 71)", () => {
  it("names a budget's file, its use, its limit and its unit", () => {
    const document = withJoined([RUST]);
    const row = document.rows.find((each) => each.id === "/rules/rust/file-size");
    const cell = row?.cells[1];
    if (row === undefined || cell === undefined) throw new Error("no file-size row");
    expect(memberDetail(row, cell)).toBe("src/main.rs · 67 / 60 bytes");
  });

  it("names a version rule's file and the version it pins", () => {
    const document = withJoined([RUST]);
    const row = document.rows.find((each) => each.id === "/rules/toolchains/rust");
    const cell = row?.cells[0];
    if (row === undefined || cell === undefined) throw new Error("no toolchain row");
    expect(memberDetail(row, cell)).toBe("rust-toolchain.toml · 1.100.0");
  });
});

describe("the fourth tile (artboards 66 to 71)", () => {
  it("counts the written rules' cells when the config draws written rules per group", () => {
    const document = withJoined([SERVER]);
    const view = complianceView(document, complianceAddress.parse(""));
    const written = document.rows
      .filter((row) => row.source === "imposed" && row.trial !== true && row.section === "written")
      .flatMap((row) => row.cells)
      .filter((cell) => cell.state === "written").length;
    expect(view.tiles[3]).toMatchObject({
      key: "written",
      label: "Written rules, no checker",
      count: written,
    });
    expect(written).toBeGreaterThan(0);
  });

  it("stays No report when the config draws written rules one row each", () => {
    const view = complianceView(withJoined([RUST]), complianceAddress.parse(""));
    expect(view.tiles[3]).toMatchObject({ key: "no_report", label: "No report" });
  });
});

describe("the headline of a grouped page (artboards 66 and 69)", () => {
  const every = complianceAddress.parse("");

  it("says none is stale when no shown check is stale", () => {
    const view = complianceView(withJoined([RUST]), every, [0, 1]);
    expect(view.headline).toBe("9 checks fail in 2 repositories, and none is stale");
  });

  it("says how many more checks are stale beside the failing ones", () => {
    const document = withJoined([RUST], withStaleReport("owner/ci", 9));
    const view = complianceView(document, every, [0, 1, 2]);
    expect(view.headline).toMatch(
      /^\d+ checks fail in 3 repositories, and \d+ more (is|are) stale$/,
    );
  });

  it("keeps the headline of a page without [matrix] as signed artboard 54 words it", () => {
    const view = complianceView(fixtureDocument(), every, [0, 1]);
    expect(view.headline).toBe("9 checks fail in 2 repositories");
  });
});

describe("the line under a joined row's title (artboard 66)", () => {
  /** Returns the line of a one-row group of `members`. */
  function lineOf(members: readonly string[]): string {
    return membersLine({
      group: "/rules/groups/toolchain",
      title: "Toolchains",
      by: "one_row",
      section: "measured",
      members: [...members],
      cells: [],
    });
  }

  it("names the language rules and counts the version-file rules", () => {
    const ids = [
      "go",
      "node",
      "node-version-file",
      "python",
      "python-version-file",
      "ruby",
      "rust",
    ];
    expect(lineOf(ids.map((id) => `/rules/toolchains/${id}`))).toBe(
      "7 rules · go, node, python, ruby, rust, 2 version files",
    );
  });

  it("says one version file in the singular", () => {
    expect(lineOf(["/rules/toolchains/go", "/rules/toolchains/node-version-file"])).toBe(
      "2 rules · go, 1 version file",
    );
  });

  it("names three members and an ellipsis when five or more have no version file to count", () => {
    const ids = ["module-lines", "rust-7", "rust-10", "standards-profiles", "rust-4"];
    expect(lineOf(ids.map((id) => `/rules/standards/${id}`))).toBe(
      "5 rules · module-lines, rust-7, rust-10, …",
    );
  });
});

const TESTS = { group: "/rules/groups/tests", title: "Tests and reviews", by: "one_row" } as const;

/** The members the tests group holds: a written rule that reaches every repository, one that reaches owner/app alone, and both suites. */
const TESTS_MEMBERS = [
  "/rules/privacy/customer-names",
  "/rules/payments/v1-signer-owed",
  "/suites/api-rust-standard",
  "/suites/app-rust-standard",
];

/** Returns `document` with the tests group's members in it, as a report's suites[].groups and rules[].groups name them. */
function withTestsGroup(document: ComplianceDocument = fixtureDocument()): ComplianceDocument {
  return {
    ...document,
    rows: document.rows.map((row) =>
      TESTS_MEMBERS.includes(row.id) && row.source !== "repository"
        ? { ...row, groups: [...row.groups, TESTS.group] }
        : row,
    ),
  };
}

describe("a group with suites drawn as one row (artboard 76)", () => {
  const document = withJoined([TESTS], withTestsGroup());
  const rows = matrixRows(document);
  const tests = rows.find((row) => row.key === "joined /rules/groups/tests");

  it("draws in the suites section, its first member's", () => {
    expect(tests?.section).toBe("suite");
  });

  it("draws each member suite only in its row", () => {
    expect(rows.map((row) => row.key)).not.toContain("/suites/<repo>-rust-standard");
    expect(rows.filter((row) => row.section === "suite").map((row) => row.key)).toEqual([
      "joined /rules/groups/tests",
    ]);
  });

  it("counts its rules and its suites, naming the suites by their pattern", () => {
    expect(tests?.ids).toBe(
      "2 rules, 2 suites · v1-signer-owed, customer-names, <repo>-rust-standard",
    );
  });

  it("names the kinds its members check, in the order of the sections", () => {
    expect(tests?.checker).toBe("suite, written");
  });

  it("shows the age of the suite that decides a cell under its chip", () => {
    expect([tests?.cells[0]?.word, tests?.cells[0]?.values]).toEqual([
      "current",
      [{ text: "3 d · +1", bad: false }],
    ]);
    expect([tests?.cells[1]?.word, tests?.cells[1]?.values]).toEqual([
      "failing",
      [{ text: "1 d · +1", bad: false }],
    ]);
  });

  it("shows no run under a cell that a suite with no run decides", () => {
    const stale = withJoined(
      [TESTS],
      withTestsGroup(withSuiteWithoutRun("/suites/app-rust-standard", "owner/app")),
    );
    const row = matrixRows(stale).find((each) => each.key === "joined /rules/groups/tests");
    expect([row?.cells[0]?.word, row?.cells[0]?.values]).toEqual([
      "stale",
      [{ text: "no run", bad: false }],
    ]);
  });

  it("counts the written rules alone in a cell no suite reaches", () => {
    expect(tests?.cells[2]?.word).toBe("1 written");
  });
});

describe("the group panel's suite members (artboard 77)", () => {
  const document = withJoined([TESTS], withTestsGroup());
  const joined = document.joined?.[0];
  const suite = (id: string) => document.rows.find((row) => row.id === id);

  it("gives a failing suite the sentence the Failing list gives it", () => {
    const api = suite("/suites/api-rust-standard");
    const cell = api?.cells[1];
    expect(api === undefined || cell === undefined ? null : memberDetail(api, cell)).toBe(
      "The run at 0b96f10, 1 day ago, failed 1 case: RUST-7.",
    );
  });

  it("gives a suite with no run the sentence the Stale list gives it", () => {
    const stale = withSuiteWithoutRun("/suites/app-rust-standard", "owner/app");
    const app = stale.rows.find((row) => row.id === "/suites/app-rust-standard");
    const cell = app?.cells[0];
    expect(app === undefined || cell === undefined ? null : memberDetail(app, cell)).toBe(
      "The suite /suites/app-rust-standard has no clean full run yet.",
    );
  });

  it("leaves another repository's suite out of the members that do not reach a repository", () => {
    expect(joined === undefined ? null : notReaching(document, joined, 0)).toEqual([]);
  });

  it("still names a rule member that does not reach a repository", () => {
    expect(joined === undefined ? null : notReaching(document, joined, 1)).toEqual([
      "/rules/payments/v1-signer-owed",
    ]);
    expect(joined === undefined ? null : notReaching(document, joined, 2)).toEqual([
      "/rules/payments/v1-signer-owed",
    ]);
  });
});
