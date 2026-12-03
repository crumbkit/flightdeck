// A board's own column (artboards 63, 64 and 65) is a column whose report
// `board rules report` made on the board itself. The page draws it first
// and tinted, heads it "this board" with "board · /" under it, names it
// "this board" in the lists, and describes its report in a card of its
// own. A board column that no rule or suite reaches, and one whose newest
// report Board refused, each get a sentence under the matrix.

import { counted } from "@crumbkit/ui/a11y";
import type { ComplianceDocument, RepositoryColumn } from "./document.ts";
import { dayClock, mono, type Phrase, phrase, shortCommit, shortName } from "./words.ts";

/** The words that head a board's column and name it in the lists. */
export const THIS_BOARD = "this board";

/** Returns the command whose report a board's column draws, for the board path `path`. */
export function reportCommand(path: string): string {
  return `board rules report --path ${path}`;
}

/** Whether a column is a board's own. */
export function isBoard(column: RepositoryColumn | undefined): boolean {
  return column?.place === "board";
}

/** Returns the tag under a board column's heading, such as "board · /", or null for a repository. */
export function boardTag(column: RepositoryColumn): string | null {
  return isBoard(column) ? `board · ${column.board_path ?? "/"}` : null;
}

/** Returns `columns`, indexes into the document's repositories, with the boards' first and each part in its order. */
export function columnOrder(document: ComplianceDocument, columns: readonly number[]): number[] {
  const board = (index: number) => isBoard(document.repositories[index]);
  return [...columns.filter(board), ...columns.filter((index) => !board(index))];
}

/** Returns `columns` counted, such as "1 board and 2 repositories", or "3 repositories" with no board. */
export function columnsCounted(document: ComplianceDocument, columns: readonly number[]): string {
  const boards = columns.filter((index) => isBoard(document.repositories[index])).length;
  const repositories = counted(columns.length - boards, "repository", "repositories");
  return boards === 0 ? repositories : `${counted(boards, "board")} and ${repositories}`;
}

/** Returns the matrix's heading over `columns`, such as "Rules and checks by repository · 1 board and 2 repositories". */
export function matrixHeading(document: ComplianceDocument, columns: readonly number[]): string {
  return `Rules and checks by repository · ${columnsCounted(document, columns)}`;
}

/** Returns how a list names the column of `name`: "this board" for a board, or else its name. */
export function placeName(document: ComplianceDocument, name: string): string {
  const column = document.repositories.find((each) => each.name === name);
  return isBoard(column) ? THIS_BOARD : name;
}

/** One line of the board's report card. */
export interface BoardReportRow {
  readonly term: string;
  readonly phrase: Phrase;
}

/** The "This board's report" card. */
export interface BoardReport {
  readonly heading: string;
  readonly rows: readonly BoardReportRow[];
}

/**
 * Returns the card that describes the report of the board column at
 * `index`: the board and its path, the commit it read, how and when the
 * report was made, and the config record the build read, when it read
 * one. Returns null for a repository's column.
 */
export function boardReport(document: ComplianceDocument, index: number): BoardReport | null {
  const column = document.repositories[index];
  if (column === undefined || !isBoard(column)) return null;
  const path = column.board_path ?? "/";
  const rows: BoardReportRow[] = [{ term: "Board", phrase: [mono(`${column.name} · ${path}`)] }];
  // A refused fetch keeps the last report, whose commit the failure carries.
  const failure = column.fetch_failure ?? null;
  const commit = column.commit ?? failure?.report_commit ?? null;
  const uncommitted = column.uncommitted ?? failure?.report_uncommitted ?? null;
  if (commit !== null) {
    const dirty = uncommitted === true ? " · with uncommitted records" : "";
    rows.push({ term: "Commit", phrase: [mono(`${shortCommit(commit)}${dirty}`)] });
  }
  const generated = column.generated ?? failure?.report_generated ?? null;
  // Another machine, such as a CI runner, is one a later reader cannot see,
  // so only a Mac's build names where the report was read.
  const where = column.fetched_here === "mac" ? " on this Mac" : "";
  rows.push({
    term: "Read",
    phrase: phrase(
      "by ",
      mono(reportCommand(path)),
      where,
      generated === null ? "" : `, ${dayClock(generated)}`,
    ),
  });
  const config = document.config ?? null;
  if (config !== null) rows.push({ term: "Config", phrase: [mono(config)] });
  return { heading: "This board's report", rows };
}

/**
 * Returns the sentence under the matrix for the board column at `index`:
 * Board's code and the last report's time when Board refused its newest
 * report, a sentence that nothing reaches it when every cell is absent, or
 * null.
 */
export function boardNote(document: ComplianceDocument, index: number): Phrase | null {
  const column = document.repositories[index];
  if (column === undefined || !isBoard(column)) return null;
  const failure = column.fetch_failure ?? null;
  if (failure !== null) {
    const last =
      failure.report_generated === null
        ? " It has no earlier report."
        : ` Its last report is from ${dayClock(failure.report_generated)}.`;
    return phrase("This board's report could not be read: ", mono(failure.code), `.${last}`);
  }
  const read = column.report === "current" || column.report === "stale";
  const reached = document.rows.some((row) => (row.cells[index]?.state ?? "absent") !== "absent");
  return read && !reached ? ["No rule or compliance suite names a path in this board."] : null;
}

/** How to check a column's report again: the command and what to do with it. */
export interface Recheck {
  readonly argv: readonly string[];
  readonly hint: string;
}

/**
 * Returns how to check `column`'s report again: for a board, its own
 * `board rules report` and the fetch that reads it; for a repository, the
 * report of its checkout and its controls job. `next` names what shows
 * the new report, "snapshot" or "read".
 */
export function recheck(column: RepositoryColumn, next: "snapshot" | "read"): Recheck {
  if (isBoard(column)) {
    return {
      argv: ["board", "rules", "report", "--path", column.board_path ?? "/"],
      hint: `Run it in the board, then run flightdeck compliance fetch and build again. The next ${next} shows the new report.`,
    };
  }
  const short = shortName(column.name);
  return {
    argv: ["board", "rules", "report", "--path", `/repos/${short}`],
    hint: `Run it in a checkout of ${short}, or re-run the controls job on main. The next ${next} shows the new report.`,
  };
}

/** Returns the noun for `count` columns: "place" or "places" when `columns`, the shown ones, hold a board, since a board is not a repository. */
export function placesNoun(
  document: ComplianceDocument,
  columns: readonly number[],
  count: number,
): string {
  return columns.some((index) => isBoard(document.repositories[index]))
    ? counted(count, "place")
    : counted(count, "repository", "repositories");
}

/** Returns the heading over the reports, such as "Reports by repository · 1 board and 3 repositories", or "· 4 configured" with no board. */
export function reportsHeading(document: ComplianceDocument): string {
  const boards = document.repositories.filter(isBoard).length;
  const all = document.repositories.length;
  const what =
    boards === 0
      ? `${all} configured`
      : `${counted(boards, "board")} and ${counted(all - boards, "repository", "repositories")}`;
  return `Reports by repository · ${what}`;
}
