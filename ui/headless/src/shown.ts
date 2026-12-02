// What the Compliance page's matrix draws once the reader has chosen its
// repositories and categories (artboards 66 to 70): the rows that reach two
// or more shown repositories, or every row under Rows › All rules, the
// sections of the categories he shows, a line for each one he hides, and the
// caption over the matrix. The headline, the tiles and the lists count the
// shown repositories in every category, so hiding a category changes only
// this.
import { counted } from "@crumbkit/ui/a11y";
import type { ComplianceView } from "./compliance.ts";
import type { MatrixRow } from "./matrix.ts";
import { andList } from "./words.ts";

/** The four parts of the matrix that the reader can hide. */
export const CATEGORIES = ["measured", "suites", "written", "trial"] as const;

/** One part of the matrix that the reader can hide. */
export type Category = (typeof CATEGORIES)[number];

/** Each category's name in the Categories menu and in its hidden line. */
const CATEGORY_WORDS: Readonly<Record<Category, { label: string; hidden: string }>> = {
  measured: { label: "Rules measured on each check", hidden: "Measured rules are hidden" },
  suites: { label: "Suites", hidden: "Suites are hidden" },
  written: { label: "Written rules", hidden: "Written rules are hidden" },
  trial: { label: "In trial", hidden: "Trial rules are hidden" },
};

/** The category of each section of the matrix. */
const SECTION_CATEGORY: Readonly<Record<LayoutSection["key"], Category>> = {
  measured: "measured",
  zero: "measured",
  suite: "suites",
  written: "written",
};

/** Whether the matrix lists the rows that reach two or more shown repositories, or every row. */
export type RowsChoice = "shared" | "all";

/** What the reader chose: the shown repositories' indexes, the rows and the hidden categories. */
export interface LayoutChoice {
  readonly columns: readonly number[];
  readonly rows: RowsChoice;
  readonly hidden: readonly Category[];
}

/** One section of the matrix as it is drawn. */
export interface LayoutSection {
  readonly key: "measured" | "zero" | "suite" | "written";
  readonly category: Category;
  readonly rows: readonly MatrixRow[];
}

/** The line a hidden category keeps, such as "Suites are hidden · 4 rows, 9 failing and 3 stale cells". */
export interface HiddenLine {
  readonly category: Category;
  readonly text: string;
}

/** A row that reaches one shown repository, which the shared-rules matrix leaves out. */
export interface SingleItem {
  readonly key: string;
  readonly name: string;
  readonly repository: string;
  /** The chip's word of its one reaching cell, such as "failing" or "4 written". */
  readonly word: string;
}

/** One entry of the Categories menu. */
export interface CategoryEntry {
  readonly category: Category;
  readonly label: string;
  /** How many rows it holds among the shown repositories, before the shared-rules filter. */
  readonly rows: number;
  readonly shown: boolean;
}

/** The matrix as the reader's choice draws it. */
export interface MatrixLayout {
  readonly sections: readonly LayoutSection[];
  /** The trial rows the matrix draws, or none when trial is hidden. */
  readonly trial: readonly MatrixRow[];
  readonly hidden: readonly HiddenLine[];
  readonly single: readonly SingleItem[];
  readonly categories: readonly CategoryEntry[];
  /** Over the matrix, such as "13 rows reach two or more of them." */
  readonly caption: string;
  /** Whether the Rows choice applies: two or more repositories are shown. */
  readonly sharing: boolean;
}

/** Returns the category of a matrix row. */
export function categoryOf(row: MatrixRow): Category {
  if (row.trial) return "trial";
  switch (row.section) {
    case "measured":
    case "zero":
      return "measured";
    case "suite":
      return "suites";
    case "written":
      return "written";
  }
}

/** Returns the indexes of `columns` where `row` reaches a repository whose report the build read, as `heads` say. */
function reached(
  row: MatrixRow,
  columns: readonly number[],
  heads: ComplianceView["columns"],
): number[] {
  return columns.filter((index) => {
    const cell = row.cells[index];
    return cell !== undefined && cell.state !== "absent" && heads[index]?.read === true;
  });
}

/** Returns how many failing and stale cells `rows` hold among `columns`, such as "9 failing and 3 stale cells". */
function cellFigures(rows: readonly MatrixRow[], columns: readonly number[]): string | null {
  let failing = 0;
  let stale = 0;
  for (const row of rows) {
    for (const index of columns) {
      const state = row.cells[index]?.state;
      if (state === "failing") failing += 1;
      if (state === "stale") stale += 1;
    }
  }
  const parts = [
    ...(failing > 0 ? [`${failing} failing`] : []),
    ...(stale > 0 ? [`${stale} stale`] : []),
  ];
  if (parts.length === 0) return null;
  return `${andList(parts)} ${failing + stale === 1 ? "cell" : "cells"}`;
}

/**
 * Returns the caption over the shared-rules matrix of `shown` repositories:
 * how many rows reach two or more of them, and how many reach one, such as
 * "13 rows reach two or more of them. 21 reach one and show on that
 * repository's page." (artboard 66) or "6 rows reach both." (artboard 69).
 */
export function sharedCaption(drawn: number, shown: number, single: number): string {
  const reach = shown === 2 ? "both" : "two or more of them";
  const caption = `${counted(drawn, "row")} ${drawn === 1 ? "reaches" : "reach"} ${reach}.`;
  if (shown <= 2 || single === 0) return caption;
  const verbs = single === 1 ? "reaches one and shows" : "reach one and show";
  return `${caption} ${single} ${verbs} on that repository's page.`;
}

/** Returns the matrix of `view` as `choice` draws it. */
export function matrixLayout(view: ComplianceView, choice: LayoutChoice): MatrixLayout {
  const { columns } = choice;
  const sharing = columns.length >= 2;
  const filtering = sharing && choice.rows === "shared";
  const parts = [
    ...view.sections.map((section) => ({ key: section.key, rows: section.rows })),
    { key: "written" as const, rows: view.written.rows },
  ];
  const trialRows = view.trial === null ? [] : [...view.trial.rows, ...view.trial.written.rows];
  const keeps = (row: MatrixRow) => !filtering || reached(row, columns, view.columns).length >= 2;
  const single: SingleItem[] = [];
  if (filtering) {
    for (const row of parts.flatMap((section) => section.rows)) {
      const at = reached(row, columns, view.columns);
      const index = at[0];
      const cell = index === undefined ? undefined : row.cells[index];
      if (at.length !== 1 || cell === undefined) continue;
      single.push({ key: row.key, name: row.name, repository: cell.repository, word: cell.word });
    }
  }
  const all = [...parts.flatMap((section) => section.rows), ...trialRows];
  const categories: CategoryEntry[] = CATEGORIES.flatMap((category) => {
    const rows = all.filter(
      (row) => categoryOf(row) === category && reached(row, columns, view.columns).length > 0,
    );
    if (category === "trial" && view.trial === null) return [];
    return [
      {
        category,
        label: CATEGORY_WORDS[category].label,
        rows: rows.length,
        shown: !choice.hidden.includes(category),
      },
    ];
  });
  const isShown = (category: Category) => !choice.hidden.includes(category);
  const sections: LayoutSection[] = parts
    .map((section): LayoutSection => {
      const category = SECTION_CATEGORY[section.key];
      return { key: section.key, category, rows: section.rows.filter(keeps) };
    })
    .filter((section) => isShown(section.category) && section.rows.length > 0);
  const hidden: HiddenLine[] = categories
    .filter((entry) => !entry.shown)
    .map((entry) => {
      const rows = all.filter((row) => categoryOf(row) === entry.category).filter(keeps);
      const figures = cellFigures(rows, columns);
      const count = counted(rows.length, "row");
      return {
        category: entry.category,
        text: `${CATEGORY_WORDS[entry.category].hidden} · ${figures === null ? count : `${count}, ${figures}`}`,
      };
    });
  const drawn = sections.reduce((sum, section) => sum + section.rows.length, 0);
  let caption = "";
  if (choice.hidden.length > 0) {
    // The same rows each hidden line counts: those of its category that the
    // Rows choice keeps.
    const hiddenRows = categories
      .filter((entry) => !entry.shown)
      .reduce(
        (sum, entry) =>
          sum + all.filter((row) => categoryOf(row) === entry.category).filter(keeps).length,
        0,
      );
    caption = `${counted(drawn, "row")} shown. ${counted(hiddenRows, "row")} ${hiddenRows === 1 ? "is" : "are"} in hidden categories.`;
  } else if (filtering) {
    caption = sharedCaption(drawn, columns.length, single.length);
  }
  return {
    sections,
    trial: isShown("trial") ? trialRows.filter(keeps) : [],
    hidden,
    single,
    categories,
    caption,
    sharing,
  };
}
