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

/** The most rules a written group may count for its item to fold into one with the repository's other small groups. */
const FOLDED_RULES = 2;

/**
 * Returns the items of the list of rows that reach one of two repositories
 * (artboard 69): grouped by repository in the matrix's column order; in
 * each, the rows with a state first in the matrix's order, then the written
 * groups from most rules to fewest, then one item for the groups of one or
 * two rules, such as "Lifecycle and Owed obligations" with "1 and 2 written".
 */
function reachOne(
  rows: readonly { row: MatrixRow; item: SingleItem; rules: number }[],
  columns: readonly number[],
  view: ComplianceView,
): SingleItem[] {
  return columns.flatMap((index) => {
    const name = view.columns[index]?.name;
    const own = rows.filter((each) => each.item.repository === name);
    const written = own.filter(
      (each) => each.row.joined !== null && each.row.section === "written",
    );
    const small = written.filter((each) => each.rules <= FOLDED_RULES);
    const large = written
      .filter((each) => each.rules > FOLDED_RULES)
      .sort((a, b) => b.rules - a.rules);
    const others = own.filter((each) => !written.includes(each));
    const folded: SingleItem[] =
      small.length < 2
        ? small.map((each) => each.item)
        : [
            {
              key: small.map((each) => each.item.key).join(" "),
              name: andList(small.map((each) => each.item.name)),
              repository: name ?? "",
              word: `${andList(small.map((each) => String(each.rules)))} written`,
            },
          ];
    return [...others.map((each) => each.item), ...large.map((each) => each.item), ...folded];
  });
}

/** One entry of the Categories menu. */
export interface CategoryEntry {
  readonly category: Category;
  readonly label: string;
  /** How many rows it holds among the shown repositories once the Rows choice applies, as its hidden line counts them. */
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
  /** The list of rows that reach one of two repositories, as its items are drawn. */
  readonly reachOne: readonly SingleItem[];
  readonly categories: readonly CategoryEntry[];
  /** Over the matrix, such as "13 rows reach two or more of them." */
  readonly caption: string;
  /** How many rows the counted sections draw, which a phone's heading names, as "6 shared rows" (artboard 73). */
  readonly drawn: number;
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

/**
 * Returns the indexes of `columns` where `row` has a cell. The caller passes
 * only the columns whose report the build read: a column with no report or
 * an unreadable one has a not-readable cell in every row, its own rules and
 * other repositories' alike, so it would make every row look shared.
 */
function reached(row: MatrixRow, columns: readonly number[]): number[] {
  return columns.filter((index) => {
    const cell = row.cells[index];
    return cell !== undefined && cell.state !== "absent";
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
  // The filter counts only columns whose report the build read, and stops
  // when fewer than two of them are shown.
  const read = columns.filter((index) => view.columns[index]?.read === true);
  const filtering = sharing && choice.rows === "shared" && read.length >= 2;
  const parts = [
    ...view.sections.map((section) => ({ key: section.key, rows: section.rows })),
    { key: "written" as const, rows: view.written.rows },
  ];
  const trialRows = view.trial === null ? [] : [...view.trial.rows, ...view.trial.written.rows];
  const keeps = (row: MatrixRow) => !filtering || reached(row, read).length >= 2;
  const singles: { row: MatrixRow; item: SingleItem; rules: number }[] = [];
  if (filtering) {
    for (const row of parts.flatMap((section) => section.rows)) {
      const at = reached(row, read);
      const index = at[0];
      const cell = index === undefined ? undefined : row.cells[index];
      if (at.length !== 1 || index === undefined || cell === undefined) continue;
      const item = { key: row.key, name: row.name, repository: cell.repository, word: cell.word };
      singles.push({ row, item, rules: row.joined?.cells[index]?.reaching.length ?? 1 });
    }
  }
  const single = singles.map((each) => each.item);
  const all = [...parts.flatMap((section) => section.rows), ...trialRows];
  // The menu, each hidden line and the caption count the same rows: those of
  // a category that the Rows choice keeps (artboard 70).
  const categories: CategoryEntry[] = CATEGORIES.flatMap((category) => {
    const rows = all.filter((row) => categoryOf(row) === category).filter(keeps);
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
  const trial = isShown("trial") ? trialRows.filter(keeps) : [];
  let caption = "";
  if (choice.hidden.length > 0) {
    // Rows shown counts the trial rows the matrix draws, as artboard 70's "5
    // rows shown" counts its 2 measured rows and 3 trial rows.
    const shownRows = drawn + trial.length;
    const hiddenRows = categories
      .filter((entry) => !entry.shown)
      .reduce((sum, entry) => sum + entry.rows, 0);
    caption = `${counted(shownRows, "row")} shown. ${counted(hiddenRows, "row")} ${hiddenRows === 1 ? "is" : "are"} in hidden categories.`;
  } else if (filtering) {
    caption = sharedCaption(drawn, columns.length, single.length);
  }
  return {
    sections,
    trial,
    hidden,
    single,
    reachOne: reachOne(singles, columns, view),
    categories,
    caption,
    drawn,
    sharing,
  };
}
