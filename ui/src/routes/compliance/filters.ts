// The Compliance page's filters beside the Show chips that the headless
// view holds: a count tile, which keeps the matrix's rows with a cell in its
// state, for No report the repositories without a report, and for In trial
// the trial rows alone, the Group chips, which keep the repositories of one
// group, and Rows, which keeps the rows that reach two or more shown
// repositories or every row. All three live in the page's address.

import { columnOrder } from "@crumbkit/flightdeck-headless/board";
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import { defineAddress, oneOf, text } from "@crumbkit/ui/address";

/** The tiles that narrow the matrix. */
export const TILES = ["failing", "stale", "current", "no_report", "written", "trial"] as const;

/** The tile, group and rows filters' address: `?tile=failing&group=Platform&rows=all`. */
export const filtersAddress = defineAddress({
  tile: oneOf(["all", ...TILES], "all"),
  group: text(""),
  rows: oneOf(["shared", "all"], "shared"),
});

/** The values the tile and group filters hold. */
export type Filters = ReturnType<typeof filtersAddress.parse>;

/** Returns the groups the repositories name, in the order they first appear. */
export function groupsOf(document: ComplianceDocument): string[] {
  const groups: string[] = [];
  for (const column of document.repositories) {
    if (column.group !== null && !groups.includes(column.group)) groups.push(column.group);
  }
  return groups;
}

/** Returns the indexes of the repositories the filters keep and the reader has not removed: a board's own column first (artboard 63), then the rest in the document's order. */
export function shownColumns(
  document: ComplianceDocument,
  filters: Filters,
  removed: readonly string[] = [],
): number[] {
  const kept = document.repositories.flatMap((column, index) => {
    if (removed.includes(column.name)) return [];
    if (filters.group !== "" && column.group !== filters.group) return [];
    if (
      filters.tile === "no_report" &&
      column.report !== "no_report" &&
      column.report !== "invalid_report"
    ) {
      return [];
    }
    return [index];
  });
  return columnOrder(document, kept);
}

/** Returns the counted rows the tile keeps: those with a cell in its state among `columns`, every row for All and No report, and none for In trial. */
export function shownRows(
  rows: readonly MatrixRow[],
  filters: Filters,
  columns: readonly number[],
): MatrixRow[] {
  const tile = filters.tile;
  if (tile === "all" || tile === "no_report") return [...rows];
  if (tile === "trial") return [];
  return rows.filter((row) => columns.some((index) => row.cells[index]?.state === tile));
}

/** Returns the trial rows the tile keeps: every one for All, No report and In trial, and none for a counted state's tile, whose count leaves them out. */
export function shownTrialRows(rows: readonly MatrixRow[], filters: Filters): MatrixRow[] {
  const tile = filters.tile;
  return tile === "all" || tile === "no_report" || tile === "trial" ? [...rows] : [];
}
