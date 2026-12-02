// A board's own column (artboards 63, 64 and 65) is a column whose report
// `board rules report` made on the board itself. The page draws it first
// and tinted, heads it "this board" with "board · /" under it, names it
// "this board" in the lists, and describes its report in a card of its
// own. A board column that no rule or suite reaches, and one whose newest
// report Board refused, each get a sentence under the matrix.

import { counted } from "@crumbkit/ui/a11y";
import type { ComplianceDocument, RepositoryColumn } from "./document.ts";
import { mono, type Phrase, phrase, shortCommit, shortMoment } from "./words.ts";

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

/** Returns the matrix's heading over `columns`, such as "Rules and checks by repository · 1 board and 2 repositories". */
export function matrixHeading(document: ComplianceDocument, columns: readonly number[]): string {
  const boards = columns.filter((index) => isBoard(document.repositories[index])).length;
  const repositories = counted(columns.length - boards, "repository", "repositories");
  const what = boards === 0 ? repositories : `${counted(boards, "board")} and ${repositories}`;
  return `Rules and checks by repository · ${what}`;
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
  if (column.commit !== null) {
    const dirty = column.uncommitted === true ? " · with uncommitted records" : "";
    rows.push({ term: "Commit", phrase: [mono(`${shortCommit(column.commit)}${dirty}`)] });
  }
  const generated = column.generated ?? column.fetch_failure?.report_generated ?? null;
  rows.push({
    term: "Read",
    phrase: phrase(
      "by ",
      mono(reportCommand(path)),
      generated === null ? "" : `, ${shortMoment(generated)}`,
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
        : ` Its last report is from ${shortMoment(failure.report_generated)}.`;
    return phrase("This board's report could not be read: ", mono(failure.code), `.${last}`);
  }
  const read = column.report === "current" || column.report === "stale";
  const reached = document.rows.some((row) => (row.cells[index]?.state ?? "absent") !== "absent");
  return read && !reached ? ["No rule or compliance suite names a path in this board."] : null;
}
