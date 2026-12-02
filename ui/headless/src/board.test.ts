import { describe, expect, it } from "vitest";
import { boardNote, boardReport, columnOrder, matrixHeading, placeName } from "./board.ts";
import { complianceAddress, complianceView } from "./compliance.ts";
import { columnHeads } from "./matrix.ts";
import { repositoryAddress, repositoryView } from "./repository.ts";
import {
  BOARD_TIMEOUT,
  fixtureDocument,
  withBoardColumn,
  withColumn,
  withEmptyBoard,
  withFailedBoardFetch,
} from "./testDocuments.ts";
import { phraseText } from "./words.ts";

const every = complianceAddress.parse("");

describe("a board's own column (artboard 63)", () => {
  const document = withBoardColumn("owner/ci");

  it("comes first, and the repositories keep the document's order", () => {
    expect(columnOrder(document, [0, 1, 2, 3])).toEqual([2, 0, 1, 3]);
    expect(columnOrder(document, [0, 1])).toEqual([0, 1]);
    expect(columnOrder(fixtureDocument(), [0, 1, 2, 3])).toEqual([0, 1, 2, 3]);
  });

  it("is headed this board with the board and its path under it", () => {
    const heads = columnHeads(document);
    expect(heads[2]).toMatchObject({ label: "this board", tag: "board · /", board: true });
    expect(heads[2]?.spoken).toBe("this board, owner/ci, board · /, report 59 min");
    expect(heads[0]).toMatchObject({ label: "owner/app", tag: null, board: false });
    expect(heads[0]?.spoken).toBe("owner/app, report 1 h");
  });

  it("counts the board apart from the repositories in the matrix's heading", () => {
    expect(matrixHeading(document, [2, 0, 1, 3])).toBe(
      "Rules and checks by repository · 1 board and 3 repositories",
    );
    expect(matrixHeading(document, [0, 1])).toBe("Rules and checks by repository · 2 repositories");
    expect(matrixHeading(fixtureDocument(), [0, 1, 2, 3])).toBe(
      "Rules and checks by repository · 4 repositories",
    );
  });

  it("is named this board in the lists, and a repository by its name", () => {
    expect(placeName(document, "owner/ci")).toBe("this board");
    expect(placeName(document, "owner/app")).toBe("owner/app");
  });

  it("describes the board's report: the board and its path, the commit, how it was read and the config record", () => {
    const report = boardReport(
      { ...document, config: "/projects/flightdeck/compliance/crumbverse.toml" },
      2,
    );
    expect(report?.heading).toBe("This board's report");
    expect(report?.rows.map((row) => [row.term, phraseText(row.phrase)])).toEqual([
      ["Board", "owner/ci · /"],
      ["Commit", "c888e03"],
      ["Read", "by board rules report --path /, 28 Nov 19:23"],
      ["Config", "/projects/flightdeck/compliance/crumbverse.toml"],
    ]);
    expect(report?.rows[2]?.phrase).toContainEqual({ mono: "board rules report --path /" });
  });

  it("says a commit with uncommitted records, and leaves the config out when it came from a file", () => {
    const dirty = withColumn("owner/ci", { uncommitted: true }, document);
    expect(boardReport(dirty, 2)?.rows.map((row) => [row.term, phraseText(row.phrase)])).toEqual([
      ["Board", "owner/ci · /"],
      ["Commit", "c888e03 · with uncommitted records"],
      ["Read", "by board rules report --path /, 28 Nov 19:23"],
    ]);
  });

  it("says the report was read on this Mac when the build ran where the fetch did", () => {
    const read = (fetched_here: "mac" | "other") =>
      boardReport(withColumn("owner/ci", { fetched_here }, document), 2)?.rows.find(
        (row) => row.term === "Read",
      );
    expect(phraseText(read("mac")?.phrase ?? [])).toBe(
      "by board rules report --path / on this Mac, 28 Nov 19:23",
    );
    expect(phraseText(read("other")?.phrase ?? [])).toBe(
      "by board rules report --path / on this machine, 28 Nov 19:23",
    );
  });

  it("counts the board and the repositories as places in the headline", () => {
    const view = complianceView(document, every);
    expect(view.headline).toBe(
      complianceView(fixtureDocument(), every).headline.replace(
        / in (\d+) repositories/,
        " in $1 places",
      ),
    );
    expect(view.headline).toContain(" places");
  });

  it("has no report card for a repository's column", () => {
    expect(boardReport(document, 0)).toBeNull();
  });

  it("puts the board's column first in the view, with its card and no note", () => {
    const view = complianceView(document, every);
    expect(view.boards.map((board) => [board.index, board.note])).toEqual([[2, null]]);
    expect(view.matrixHeading).toBe("Rules and checks by repository · 1 board and 3 repositories");
  });
});

describe("a board column that nothing reaches (artboard 64)", () => {
  it("says no rule or suite names a path in the board", () => {
    const note = boardNote(withEmptyBoard("owner/ci"), 2);
    expect(note === null ? null : phraseText(note)).toBe(
      "No rule or compliance suite names a path in this board.",
    );
  });

  it("says nothing for a board a rule reaches", () => {
    expect(boardNote(withBoardColumn("owner/ci"), 2)).toBeNull();
  });

  it("leaves a document with no board as it was", () => {
    const view = complianceView(fixtureDocument(), every);
    expect(view.boards).toEqual([]);
    expect(view.matrixHeading).toBe("Rules and checks by repository · 4 repositories");
  });
});

describe("a board whose report Board refused (artboard 65)", () => {
  const document = withFailedBoardFetch("owner/ci");

  it("names Board's code and the time of the last report", () => {
    const note = boardNote(document, 2);
    expect(note === null ? null : phraseText(note)).toBe(
      `This board's report could not be read: ${BOARD_TIMEOUT}. Its last report is from 28 Nov 19:23.`,
    );
    expect(note).toContainEqual({ mono: BOARD_TIMEOUT });
  });

  it("says when there is no earlier report", () => {
    const none = withColumn(
      "owner/ci",
      {
        fetch_failure: {
          code: BOARD_TIMEOUT,
          fetched_at: "2026-11-29T03:18:00Z",
          report_generated: null,
        },
      },
      document,
    );
    const note = boardNote(none, 2);
    expect(note === null ? null : phraseText(note)).toBe(
      `This board's report could not be read: ${BOARD_TIMEOUT}. It has no earlier report.`,
    );
  });

  it("does not call the board a repository that sent no report in the headline", () => {
    const view = complianceView(document, every);
    const repositories = document.repositories.filter(
      (column) =>
        column.place !== "board" && column.report !== "current" && column.report !== "stale",
    ).length;
    expect(view.headline).toContain(
      `${repositories} ${repositories === 1 ? "repository" : "repositories"} sent no report`,
    );
    expect(view.headline).toContain(" place");
  });

  it("lists the board without a current report, with Board's code", () => {
    const view = complianceView(document, every);
    const item = view.missing.items.find((each) => each.repository === "owner/ci");
    expect(item?.word).toBe("no report");
    expect(item?.detail).toBe(
      `Its report could not be read: ${BOARD_TIMEOUT}, so its rules and suites have no state.`,
    );
  });
});

describe("a board's own page (artboard 63's board column, opened)", () => {
  const document = withBoardColumn("owner/ci");

  it("checks the board again with its own command and words", () => {
    const view = repositoryView(document, "owner/ci", repositoryAddress.parse(""));
    expect(view?.selected?.recheck).toEqual({
      argv: ["board", "rules", "report", "--path", "/"],
      hint: "Run it in the board, then run flightdeck compliance fetch and build again. The next snapshot shows the new report.",
    });
  });

  it("keeps a repository's command and words for a repository", () => {
    const view = repositoryView(document, "owner/api", repositoryAddress.parse(""));
    expect(view?.selected?.recheck.argv).toEqual([
      "board",
      "rules",
      "report",
      "--path",
      "/repos/api",
    ]);
  });
});
