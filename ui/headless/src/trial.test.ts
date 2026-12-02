import { describe, expect, it } from "vitest";
import { complianceAddress, complianceView } from "./compliance.ts";
import type { ComplianceDocument } from "./document.ts";
import { repositoryAddress, repositoryView } from "./repository.ts";
import { rulesAddress, rulesView } from "./rules.ts";
import { fixtureDocument, withoutRepository, withPassing, withTrial } from "./testDocuments.ts";

const every = complianceAddress.parse("");

/** The rules the trial fixture puts in trial: every counted failure but the api suite's. */
const TRIAL = [
  "/rules/docs/reference",
  "/rules/docs/tree",
  "/rules/payments/v1-signer",
  "/rules/privacy/owner-name",
  "/rules/rust/file-size",
  "/rules/rust/no-serve-all",
  "/rules/toolchains/rust",
];

/** The fixture with TRIAL in trial and owner/api's suite passing, so no counted check fails. */
function trialFixture(document: ComplianceDocument = fixtureDocument()): ComplianceDocument {
  return withTrial(TRIAL, withPassing("owner/api", "/suites/api-rust-standard", document));
}

describe("complianceView of a document with trial rows (artboard 60)", () => {
  const view = complianceView(trialFixture(withoutRepository("owner/gone")), every);

  it("says that no counted check fails, and how many repositories it read", () => {
    expect(view.headline).toBe("No counted check fails in 3 repositories, and none is stale");
  });

  it("notes under the headline what the trial checks read and that they are not counted", () => {
    expect(view.trialNote).toBe(
      "11 trial checks fail. Trial rules warn first and are left out of these counts.",
    );
    expect(view.trialLink).toBe("See the trial list");
  });

  it("adds a fifth tile of the trial checks, with their figures in place of a chip", () => {
    expect(view.tiles.map((tile) => [tile.key, tile.count])).toEqual([
      ["failing", 0],
      ["stale", 0],
      ["current", 2],
      ["no_report", 0],
      ["trial", 11],
    ]);
    expect(view.tiles[4]).toMatchObject({
      label: "In trial, not counted",
      caption: "11 failing",
      target: "trial",
    });
  });

  it("leaves the trial rows out of the counted sections and draws them under In trial", () => {
    expect(view.sections.flatMap((section) => section.rows.map((row) => row.id))).toEqual([
      "/suites/<repo>-rust-standard",
    ]);
    expect(view.trial?.heading).toBe(
      "In trial · warns only, not counted in the headline, the tiles, the column counts or a group",
    );
    expect(view.trial?.rows.map((row) => [row.id, row.trial])).toEqual([
      ["/rules/docs/reference", true],
      ["/rules/docs/tree", true],
      ["/rules/privacy/owner-name", true],
      ["/rules/rust/file-size", true],
      ["/rules/rust/no-serve-all", true],
      ["/rules/toolchains/rust", true],
      ["/rules/payments/v1-signer", true],
    ]);
  });

  it("lists the trial checks in the Trial list, failing first, and none in Failing", () => {
    expect(view.failing.items).toEqual([]);
    expect(view.failing.empty).toBe("No counted check fails.");
    expect(view.trial?.listHeading).toBe("Trial · 11 failing");
    expect(view.trial?.listCaption).toBe("Warns only");
    expect(view.trial?.items.map((item) => [item.repositories, item.rule])).toEqual([
      [["owner/api", "owner/ci"], "/rules/docs/reference"],
      [["owner/api"], "/rules/docs/tree"],
      [["owner/ci"], "/rules/docs/tree"],
      [["owner/api"], "/rules/privacy/owner-name"],
      [["owner/api"], "/rules/rust/file-size"],
      [["owner/api"], "/rules/rust/no-serve-all"],
      [["owner/api"], "/rules/toolchains/rust"],
      [["owner/app", "owner/api", "owner/ci"], "/rules/payments/v1-signer"],
    ]);
  });
});

describe("complianceView of a document with trial rows and a column with no report (artboard 62)", () => {
  it("says how many repositories have no current report", () => {
    const view = complianceView(trialFixture(), every);
    expect(view.headline).toBe(
      "No counted check fails in 3 repositories, and 1 has no current report",
    );
  });

  it("keeps the counted headline when a counted check fails", () => {
    const view = complianceView(withTrial(["/rules/rust/file-size"]), every);
    expect(view.headline).toBe("11 checks fail in 3 repositories, and 1 repository sent no report");
  });

  it("names a report older than the trial rules in the In trial heading and the Trial list", () => {
    // owner/app's report names no trial rule, neither among its rules nor
    // as one that reaches no file, so it read the set before them.
    const document = trialFixture();
    const app = document.repositories[0];
    const older = {
      ...document,
      rows: document.rows.map((row) =>
        row.trial === true
          ? {
              ...row,
              cells: row.cells.map((cell, at) =>
                at === 0 ? { ...cell, state: "absent" as const } : cell,
              ),
            }
          : row,
      ),
    };
    const view = complianceView(older, every);
    const generated = new Date(app?.generated ?? "");
    const day = `${generated.getUTCDate()} ${generated.toLocaleString("en-GB", { month: "short", timeZone: "UTC" })}`;
    expect(view.trial?.heading).toBe(
      `In trial · not counted · owner/app's report is from ${day}, before the trial rules, so it shows none`,
    );
    expect(view.trial?.older).toBe(
      `Reports older than the trial rules: owner/app (${day}). Fetch again to see them.`,
    );
  });
});

describe("a report that reads another rule set", () => {
  it("is not named as older than the trial rules, since fetching again would not help", () => {
    const document = trialFixture();
    const other = {
      ...document,
      repositories: document.repositories.map((column, at) =>
        at === 0 && column.drift !== null
          ? { ...column, drift: { ...column.drift, other_set: true } }
          : column,
      ),
      rows: document.rows.map((row) =>
        row.trial === true
          ? {
              ...row,
              cells: row.cells.map((cell, at) =>
                at === 0 ? { ...cell, state: "absent" as const } : cell,
              ),
            }
          : row,
      ),
    };
    const view = complianceView(other, every);
    expect(view.trial?.heading).toBe(
      "In trial · warns only, not counted in the headline, the tiles, the column counts or a group",
    );
    expect(view.trial?.older).toBeNull();
  });
});

describe("the roll-up of the groups that hold a trial member", () => {
  it("rolls each group up over its counted members and adds the trial members beside", () => {
    const view = complianceView(trialFixture(), every);
    const rust = view.rollUp?.groups.find((group) => group.id === "/rules/groups/rust");
    expect(view.rollUp?.caption).toBe("Counts only counted members");
    expect(rust?.members).toBe("5 members, 3 in trial");
    expect(rust?.cells.map((cell) => [cell.kind, cell.word, cell.caption])).toEqual([
      ["state", "written", "+3 trial"],
      ["state", "written", "+3 trial"],
      ["state", "written", "+3 trial"],
      ["state", "no report", "+3 trial"],
    ]);
  });

  it('reads "trial only" with the trial figures where every reaching member is in trial', () => {
    const document = withTrial([
      "/rules/payments/v1-signer",
      "/rules/payments/v1-signer-owed",
      "/rules/rust/server",
    ]);
    const view = complianceView(document, every);
    const server = view.rollUp?.groups.find((group) => group.id === "/rules/groups/server");
    expect(server?.cells.map((cell) => [cell.kind, cell.word, cell.caption])).toEqual([
      ["trial", "trial only", "1 failing · 2 written"],
      ["trial", "trial only", "1 failing · 1 written"],
      ["trial", "trial only", "1 failing · 1 written"],
      ["trial", "trial only", "3 no report"],
    ]);
    expect(view.rollUp?.heading).toBe("Group roll-up · 2 groups with trial members");
  });
});

describe("complianceView of a document with no trial row (artboard 61)", () => {
  it("draws none of the trial elements", () => {
    const view = complianceView(fixtureDocument(), every);
    expect(view.trial).toBeNull();
    expect(view.trialNote).toBeNull();
    expect(view.rollUp).toBeNull();
    expect(view.failing.empty).toBeNull();
    expect(view.tiles.map((tile) => tile.key)).toEqual([
      "failing",
      "stale",
      "current",
      "no_report",
    ]);
  });
});

describe("the pages beside the Compliance page", () => {
  const document = withTrial(["/rules/rust/file-size", "/rules/payments/v1-signer-owed"]);

  it("tag a trial rule on the Rules page and leave it out of the headline and the tiles", () => {
    const before = rulesView(fixtureDocument(), rulesAddress.parse(""));
    const view = rulesView(document, rulesAddress.parse(""));
    const size = view.rules.find((rule) => rule.id === "/rules/rust/file-size");
    expect(size).toMatchObject({ trial: true, state: "failing" });
    expect(view.headline).toBe(before.headline.replace("7 of them fail", "6 of them fail"));
    expect(view.tiles.find((tile) => tile.key === "failing")?.count).toBe(
      (before.tiles.find((tile) => tile.key === "failing")?.count ?? 0) - 1,
    );
  });

  it("mark a lacking trial rule in a report's drift and leave it out of whether the report drifts", () => {
    const view = rulesView(document, rulesAddress.parse(""));
    const api = view.reports.find((report) => report.name === "owner/api");
    expect(api?.driftItems).toEqual([
      "Lacks /rules/go/vet",
      "Lacks /rules/payments/v1-signer-owed (trial, not counted)",
    ]);
    expect(api?.drift).toBe("drifts");
  });

  it("tag a trial rule on a repository's page and leave it out of the headline", () => {
    const view = repositoryView(document, "owner/api", repositoryAddress.parse(""));
    expect(view?.measured.rows.find((row) => row.id === "/rules/rust/file-size")?.trial).toBe(true);
    expect(view?.headline).toBe("owner/api fails 6 rules and 1 audit");
  });
});

describe("the trial headline over the shown repositories", () => {
  it("counts only the shown repositories when no counted check fails", () => {
    const view = complianceView(trialFixture(withoutRepository("owner/gone")), every, [0]);
    expect(view.headline).toMatch(/^No counted check fails in 1 repository,/);
  });

  it("names a shown column with no report, and leaves out one that is not shown", () => {
    const document = trialFixture();
    const gone = document.repositories.findIndex((column) => column.name === "owner/gone");
    const shown = complianceView(document, every, [0, gone]);
    expect(shown.headline).toBe(
      "No counted check fails in 1 repository, and 1 has no current report",
    );
    const without = complianceView(document, every, [0]);
    expect(without.headline).not.toContain("no current report");
  });
});
