// The matrix rows that stand for several rules (artboards 66 and 71): a
// group the compliance config draws as one row, and a group's written rules
// drawn as one row. The build writes each one in the document's `joined`,
// with each cell's worst state and the members that reach and decide it;
// this module turns it into a matrix row whose cells show each repository's
// own values, read from the members' rows.
import { counted } from "@crumbkit/ui/a11y";
import { failureDetail, measuredText, runCaption, stalePhrase } from "./cells.ts";
import type { Cell, ComplianceDocument, JoinedRow, RepositoryColumn, Row } from "./document.ts";
import { findingCaption } from "./findings.ts";
import {
  cellWord,
  checkerField,
  checkerWord,
  checkKind,
  numberWord,
  phraseText,
  shortName,
  spokenState,
  suitePattern,
} from "./words.ts";

/** One value under a cell's chip, such as "rust 1.100.0" or "256 / 200", and whether it reads in the failing colour. */
export interface CellValue {
  readonly text: string;
  readonly bad: boolean;
}

/** The most entries a joined row lists under its title before it ends the list with "…". */
const NAMES_SHOWN = 4;

/** The most entries it lists when it counts the version-file rules in one entry, as artboard 66's Toolchains does. */
const NAMES_SHOWN_FOLDED = 6;

/** The end of a version-file rule's short name, such as node-version-file. */
const VERSION_FILE = "-version-file";

/**
 * Returns what one member measured in one repository, or null when it
 * measured nothing to show: a version rule's pinned version after the rule's
 * short name, a budget's use against its limit, a suite's run age, a failing
 * v3 rule's caption, or "unreadable" after the short name of a rule whose
 * result cannot be read. `named` puts the short name before a budget's
 * value, for a cell that lists several.
 */
export function memberValue(row: Row, cell: Cell, named: boolean): CellValue | null {
  const short = shortName(row.id);
  const bad = cell.state === "failing";
  if (cell.state === "absent") return null;
  if (row.section === "suite") return { text: runCaption(cell.run, cell.age_s), bad: false };
  if (cell.state === "not_readable") {
    return cell.facts === null ? null : { text: `${short} unreadable`, bad: false };
  }
  const facts = cell.facts;
  if (facts === null) return null;
  const finding = findingCaption(row, cell);
  if (finding !== null) return { text: named ? `${short} ${finding}` : finding, bad };
  switch (checkKind(row.checker)) {
    case "version": {
      const pin = facts.behind[0] ?? facts.pins[0];
      return pin === undefined ? null : { text: `${short} ${pin.found}`, bad };
    }
    case "budget": {
      if (facts.used === null || facts.max === null) return null;
      const text = `${numberWord(facts.used)} / ${numberWord(facts.max)}`;
      return { text: named ? `${short} ${text}` : text, bad };
    }
    default:
      return null;
  }
}

/** Returns how close a budget member is to its limit, so the tightest leads; 0 for any other member. */
function closeness(row: Row, cell: Cell): number {
  const facts = cell.facts;
  if (checkKind(row.checker) !== "budget" || facts === null) return 0;
  if (facts.used === null || facts.max === null || facts.max === 0) return 0;
  return facts.used / facts.max;
}

/** The start of a suite's path, which no rule's path shares. */
const SUITES = "/suites/";

/**
 * Returns the line under a joined row's title: how many rules it stands for
 * and their short names, such as "4 rules · agents-md, readme, docs-tree,
 * handoff". The version-file rules are counted in one entry after the other
 * names, as "7 rules · go, node, python, ruby, rust, 2 version files" (artboard
 * 66). Past four entries, or six when one counts version files, it shows
 * three and "…"; members that share one short name, such as a rule each
 * repository keeps under its own folder, are named once, "in each repository".
 * Suites are counted after the rules and named after them, the suites of one
 * pattern once as "<repo>-review" over `repositories`, as artboard 76 does.
 */
export function membersLine(joined: JoinedRow, repositories: readonly string[] = []): string {
  const rules = joined.members.filter((id) => !id.startsWith(SUITES));
  const suites = joined.members.filter((id) => id.startsWith(SUITES));
  const names = [...new Set(rules.map(shortName))];
  const shortNames = repositories.map(shortName);
  const suiteNames = [
    ...new Set(
      suites.map((id) => {
        const pattern = suitePattern(id, shortNames);
        return pattern === null ? shortName(id) : `<repo>-${pattern}`;
      }),
    ),
  ];
  const count = [
    ...(rules.length === 0 ? [] : [counted(rules.length, "rule")]),
    ...(suites.length === 0 ? [] : [counted(suites.length, "suite")]),
  ].join(", ");
  if (suites.length === 0 && names.length === 1 && joined.members.length > 1) {
    return `${count} · ${names[0]} in each repository`;
  }
  const files = names.filter((name) => name.endsWith(VERSION_FILE)).length;
  const entries = [
    ...names.filter((name) => !name.endsWith(VERSION_FILE)),
    ...(files === 0 ? [] : [counted(files, "version file")]),
    ...suiteNames,
  ];
  const most = files === 0 ? NAMES_SHOWN : NAMES_SHOWN_FOLDED;
  const shown =
    entries.length <= most ? entries.join(", ") : `${entries.slice(0, 3).join(", ")}, …`;
  return `${count} · ${shown}`;
}

/** The members of a joined row, its imposed rules and its suites, as the document's rows, by path. */
export function memberRows(document: ComplianceDocument, joined: JoinedRow): Row[] {
  return joined.members.flatMap((id) => {
    const row = document.rows.find(
      (each) => each.id === id && (each.source === "imposed" || each.section === "suite"),
    );
    return row === undefined ? [] : [row];
  });
}

/**
 * Returns the members of `joined` that do not reach the repository at
 * `index`, by path, leaving out a suite that reaches another repository:
 * each repository runs its own suite, so another's is no gap (artboard 77).
 */
export function notReaching(
  document: ComplianceDocument,
  joined: JoinedRow,
  index: number,
): string[] {
  const reaching = joined.cells[index]?.reaching ?? [];
  const rows = memberRows(document, joined);
  return joined.members.filter((id) => {
    if (reaching.includes(id)) return false;
    const row = rows.find((each) => each.id === id);
    const elsewhere = row?.cells.some((cell) => cell.state !== "absent") ?? false;
    return !(row?.section === "suite" && elsewhere);
  });
}

/** One cell of a joined row, before the matrix gives it its finding parts. */
export interface JoinedCellView {
  readonly repository: string;
  readonly state: Cell["state"];
  readonly word: string;
  /** Under the chip in a matrix of more than two repositories: the deciding member's value. */
  readonly values: readonly CellValue[];
  /** Under the chip in a matrix of two repositories or fewer: each reaching member's value. */
  readonly wide: readonly CellValue[];
  readonly spoken: string;
}

/** Returns how many repositories `row` reaches. */
function reach(row: Row): number {
  return row.cells.filter((cell) => cell.state !== "absent").length;
}

/**
 * Returns the reaching members of a joined cell, the deciding ones first,
 * the tightest budget first, then the member that reaches the most
 * repositories, as artboard 69 puts flare's rust pin before its node pin,
 * then by path.
 */
function ordered(
  members: readonly Row[],
  cell: JoinedRow["cells"][number],
  index: number,
): { row: Row; cell: Cell }[] {
  return members
    .filter((row) => cell.reaching.includes(row.id))
    .flatMap((row) => {
      const own = row.cells[index];
      return own === undefined ? [] : [{ row, cell: own }];
    })
    .sort(
      (a, b) =>
        Number(cell.deciding.includes(b.row.id)) - Number(cell.deciding.includes(a.row.id)) ||
        closeness(b.row, b.cell) - closeness(a.row, a.cell) ||
        reach(b.row) - reach(a.row) ||
        a.row.id.localeCompare(b.row.id),
    );
}

/** Returns the cell of `joined` in `column`, the column at `index`. */
export function joinedCell(
  joined: JoinedRow,
  members: readonly Row[],
  index: number,
  column: RepositoryColumn,
): JoinedCellView {
  const cell = joined.cells[index] ?? {
    repository: column.name,
    state: "absent" as const,
    reaching: [],
    deciding: [],
  };
  const reaching = ordered(members, cell, index);
  const firstCode = reaching.find((each) => cell.deciding.includes(each.row.id))?.cell.code ?? null;
  const written = cell.state === "written";
  const word = written
    ? `${cell.reaching.length} written`
    : cellWord(cell.state, cell.state === "not_readable" ? firstCode : null);
  let values: CellValue[];
  let wide: CellValue[];
  if (written) {
    const owed = reaching.filter((each) => each.row.kind === "obligation").length;
    values = owed === 0 ? [] : [{ text: `${owed} owed`, bad: false }];
    wide = values;
  } else {
    const narrow = reaching
      .map((each) => memberValue(each.row, each.cell, false))
      .find((value) => value !== null);
    values = narrow === undefined ? [] : [narrow];
    const named = reaching.flatMap((each) => {
      const value = memberValue(each.row, each.cell, true);
      return value === null ? [] : [{ value, version: checkKind(each.row.checker) === "version" }];
    });
    const versions = named.filter((each) => each.version).map((each) => each.value);
    const line =
      versions.length === 0
        ? []
        : [
            {
              text: versions.map((value) => value.text).join(" · "),
              bad: versions.some((value) => value.bad),
            },
          ];
    const others = named.filter((each) => !each.version).map((each) => each.value);
    wide = named[0]?.version === true ? [...line, ...others] : [...others, ...line];
  }
  const said = values.map((value) => value.text).join(", ");
  const spoken = `${column.name}, ${joined.title}: ${written ? word : spokenState(cell.state, firstCode)}`;
  return {
    repository: column.name,
    state: cell.state,
    word,
    values,
    wide,
    spoken: said === "" ? spoken : `${spoken}, ${said}`,
  };
}

/** The matrix's sections, in the order it draws them. */
const SECTIONS: readonly Row["section"][] = ["measured", "zero", "suite", "written"];

/**
 * Returns what checks a joined row's members: their shared checker word,
 * such as "version", or "written". A row with suites lists the words of
 * its members in the order of the sections, "suite" for a suite and
 * "written" for a written rule, such as "suite, written" (artboard 76); a
 * row of rules whose checkers differ reads "mixed".
 */
export function joinedChecker(joined: JoinedRow, members: readonly Row[]): string {
  if (joined.by === "written") return "written";
  const ordered = [...members].sort(
    (a, b) => SECTIONS.indexOf(a.section) - SECTIONS.indexOf(b.section),
  );
  const words = [...new Set(ordered.map((row) => checkerWord(row.checker, false)))];
  if (!members.some((row) => row.section === "suite")) {
    return words.length === 1 ? (words[0] ?? "") : "mixed";
  }
  // With suites, each section a member draws in names itself, and a
  // measured or zero member its checker.
  const kinds = ordered.map((row) =>
    row.section === "suite" || row.section === "written"
      ? row.section
      : checkerWord(row.checker, false),
  );
  return [...new Set(kinds)].join(", ");
}

/**
 * Returns what a member measured in one repository as the group panel says
 * it (artboard 71), such as "AGENTS.md · 256 / 200 words" or
 * "rust-toolchain.toml · 1.100.0", or for a failing or stale suite the
 * sentence the Failing or Stale list gives it; null for a written or absent
 * cell.
 */
export function memberDetail(row: Row, cell: Cell): string | null {
  if (row.section === "suite") {
    // A suite says what the Failing or Stale list says of it (artboard 77).
    const stale = stalePhrase(row, cell);
    return stale === null ? failureDetail(row, cell) : phraseText(stale);
  }
  const facts = cell.facts;
  if (cell.state === "written" || cell.state === "absent" || facts === null) return null;
  switch (checkKind(row.checker)) {
    case "budget": {
      if (facts.used === null || facts.max === null) return measuredText(row, cell);
      const file = (facts.over[0]?.file ?? facts.files[0] ?? "").replace(/^\//, "");
      const unit = checkerField(row.checker, "unit") ?? "units";
      const measure = `${numberWord(facts.used)} / ${numberWord(facts.max)} ${unit}`;
      return file === "" ? measure : `${file} · ${measure}`;
    }
    case "version": {
      const pin = facts.behind[0] ?? facts.pins[0];
      return pin === undefined
        ? measuredText(row, cell)
        : `${pin.file.replace(/^\//, "")} · ${pin.found}`;
    }
    default:
      return measuredText(row, cell);
  }
}
