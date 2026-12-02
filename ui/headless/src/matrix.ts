// The matrix of rules and checks by repository that the Compliance page
// draws (artboards 46 and 54): one row per rule, one row per suite that each
// repository runs as its own copy, and a cell per repository.
//
// A board's own column heads with "this board" and its tag, from
// ./board.ts. The page draws every board column before the repositories'
// columns (`columnOrder` in ./board.ts), and any regrouping of the matrix
// keeps that order.

import { boardTag, isBoard, THIS_BOARD } from "./board.ts";
import { cellCaption } from "./cells.ts";
import {
  CELL_STATES_WORST_FIRST,
  type Cell,
  type ComplianceDocument,
  type JoinedRow,
  type RepositoryColumn,
  type Row,
  type Section,
} from "./document.ts";
import { type FindingKind, type FindingPart, findingKind, findingParts } from "./findings.ts";
import {
  type CellValue,
  joinedCell,
  joinedChecker,
  memberRows,
  membersLine,
  memberValue,
} from "./joined.ts";
import {
  ageWord,
  cellWord,
  checkerWord,
  reportWord,
  rowName,
  shortName,
  spokenState,
} from "./words.ts";

/** One column's heading: the repository, or "this board" with its tag, and the age of its report. */
export interface ColumnHead {
  readonly name: string;
  /** The heading's link: the repository's name, or "this board" for a board's own column. */
  readonly label: string;
  /** Under a board's heading, such as "board · /"; null for a repository. */
  readonly tag: string | null;
  /** Whether the column is a board's own, which the page draws first and tinted. */
  readonly board: boolean;
  /** Under the name: "report 3 h", "no report" or "invalid report". */
  readonly caption: string;
  /** Whether the report is older than the window. */
  readonly stale: boolean;
  /** Whether the build read the repository's report, current or stale; the shared-rules filter counts only these columns. */
  readonly read: boolean;
  readonly spoken: string;
}

/** One cell of the matrix. */
export interface MatrixCell {
  readonly repository: string;
  readonly state: Cell["state"];
  /** The chip's word, such as "failing", "no report" or "–" for a rule that does not apply. */
  readonly word: string;
  /** Under the chip, such as "1,184", "2 left" or "2 d · +6"; null when the chip says it all. */
  readonly caption: string | null;
  /** The kind of a failing v3 rule's caption, such as "matches", which the key under the matrix explains; null otherwise. */
  readonly finding: FindingKind | null;
  /** Each part of a failing v3 rule's caption with its kind, which the key under the matrix explains; empty otherwise. */
  readonly findings: readonly FindingPart[];
  /** The values under the chip in a matrix of more than two repositories, such as "rust 1.100.0" or "256 / 200". */
  readonly values: readonly CellValue[];
  /** The values under the chip in a matrix of two repositories or fewer, each member's named. */
  readonly wide: readonly CellValue[];
  /** What a screen reader says for the cell: its repository, its row, its state and its caption. */
  readonly spoken: string;
}

/** One row of the matrix. */
export interface MatrixRow {
  /** Unique among the rows: the rule's path and source, or the suite's pattern. */
  readonly key: string;
  /** The rule's path, or the suite's path with `<repo>` for each repository's name. */
  readonly id: string;
  readonly section: Section;
  /** Whether the row is an imposed rule in trial, which no count holds. */
  readonly trial: boolean;
  readonly name: string;
  /** What checks it, such as "budget · words" or "<repo>-rust-standard". */
  readonly checker: string;
  /** The document's rows the matrix row is built from: one for a rule, one per repository for a suite, each member of a joined row. */
  readonly rows: readonly Row[];
  /** The joined row it draws, for a group drawn as one row; null otherwise. */
  readonly joined: JoinedRow | null;
  /** Under a joined row's title: its rule count and members' short names; null otherwise. */
  readonly ids: string | null;
  readonly cells: readonly MatrixCell[];
}

/** Returns the heading of each column. */
export function columnHeads(document: ComplianceDocument): ColumnHead[] {
  return document.repositories.map((column) => {
    const caption =
      column.age_s !== null && (column.report === "current" || column.report === "stale")
        ? `report ${ageWord(column.age_s)}`
        : reportWord(column.report);
    const stale = column.report === "stale";
    const board = isBoard(column);
    const tag = boardTag(column);
    const named = board ? `${THIS_BOARD}, ${column.name}, ${tag}` : column.name;
    return {
      name: column.name,
      label: board ? THIS_BOARD : column.name,
      tag,
      board,
      caption,
      stale,
      read: column.report === "current" || column.report === "stale",
      spoken: `${named}, ${caption}${stale ? ", stale" : ""}`,
    };
  });
}

/** The words a suite's path writes in lower case that a name for people spells with other capitals. */
const SPELLED: Readonly<Record<string, string>> = {
  typescript: "TypeScript",
  javascript: "JavaScript",
};

/** Returns a suite's name for people from the rest of its path, such as "TypeScript standard audit" from "typescript-standard". */
export function suiteName(rest: string): string {
  const words = rest.split("-").filter((word) => word !== "");
  const first = words[0] ?? rest;
  const spelled = SPELLED[first] ?? `${first.charAt(0).toUpperCase()}${first.slice(1)}`;
  return [spelled, ...words.slice(1), "audit"].join(" ");
}

/** Returns the matrix cell of `cell`, in `row`, in `column`. */
function matrixCell(name: string, row: Row, cell: Cell, column: RepositoryColumn): MatrixCell {
  const caption = cellCaption(row, cell, column);
  const spoken = `${column.name}, ${name}: ${spokenState(cell.state, cell.code)}`;
  const finding = findingKind(row, cell);
  // A current cell shows its own value, such as its pin; any other cell
  // keeps its caption, a failing pin or budget in the failing colour.
  const failed = cell.state === "failing" && (cell.result === "over" || cell.result === "behind");
  const value = cell.state === "current" ? memberValue(row, cell, false) : null;
  const shown = value === null ? [] : [value];
  const values = caption === null ? shown : [{ text: caption, bad: finding !== null || failed }];
  const said = values.map((each) => each.text).join(", ");
  return {
    repository: column.name,
    state: cell.state,
    word: cellWord(cell.state, cell.code),
    caption,
    finding,
    findings: findingParts(row, cell),
    values,
    wide: values,
    spoken: said === "" ? spoken : `${spoken}, ${said}`,
  };
}

/** Returns the matrix row of a rule. */
function ruleRow(document: ComplianceDocument, row: Row): MatrixRow {
  const name = rowName(row);
  return {
    key: `${row.id} ${row.source ?? "suite"}`,
    id: row.id,
    section: row.section,
    trial: row.trial === true,
    name,
    checker: checkerWord(row.checker, false),
    rows: [row],
    joined: null,
    ids: null,
    cells: document.repositories.map((column, index) => {
      const cell = row.cells[index] ?? absent(column.name);
      return matrixCell(name, row, cell, column);
    }),
  };
}

/** The cell of a row that does not reach `repository`. */
function absent(repository: string): Cell {
  return {
    repository,
    state: "absent",
    code: null,
    result: null,
    facts: null,
    run: null,
    age_s: null,
  };
}

/** Returns the part of a suite's path after a repository's short name, such as "rust-standard". */
function suitePattern(id: string, shortNames: readonly string[]): string | null {
  const name = id.startsWith("/suites/") ? id.slice("/suites/".length) : null;
  if (name === null) return null;
  // The longest name first, so `api-gateway-review` is api-gateway's and not api's.
  const owner = [...shortNames]
    .sort((a, b) => b.length - a.length)
    .find((short) => name.startsWith(`${short}-`));
  return owner === undefined ? null : name.slice(owner.length + 1);
}

/**
 * Returns the suites' rows. A suite named for a repository, such as
 * /suites/api-rust-standard, joins the other repositories' suites of the
 * same pattern in one row, and each column takes its own repository's
 * suite. A suite named for no repository keeps a row of its own.
 */
function suiteRows(document: ComplianceDocument, rows: readonly Row[]): MatrixRow[] {
  const shortNames = document.repositories.map((column) => shortName(column.name));
  const patterns = new Map<string, Row[]>();
  const result: MatrixRow[] = [];
  for (const row of rows) {
    const pattern = suitePattern(row.id, shortNames);
    if (pattern === null) {
      result.push({ ...ruleRow(document, row), name: shortName(row.id), checker: row.id });
      continue;
    }
    const members = patterns.get(pattern);
    if (members === undefined) patterns.set(pattern, [row]);
    else members.push(row);
  }
  for (const [pattern, members] of patterns) {
    const first = members[0];
    if (first === undefined) continue;
    const name = suiteName(pattern);
    const cells = document.repositories.map((column, index) => {
      const own = members.find((row) => row.id === `/suites/${shortName(column.name)}-${pattern}`);
      const reaching = members.find((row) => row.cells[index]?.state !== "absent");
      const row = own ?? reaching ?? first;
      return matrixCell(name, row, row.cells[index] ?? absent(column.name), column);
    });
    result.push({
      key: `/suites/<repo>-${pattern}`,
      id: `/suites/<repo>-${pattern}`,
      section: "suite",
      trial: false,
      name,
      checker: `<repo>-${pattern}`,
      rows: members,
      joined: null,
      ids: null,
      cells,
    });
  }
  return result;
}

/** Returns the rank of a matrix row's worst cell, with an absent cell ranked last. */
function worstRank(row: MatrixRow): number {
  const ranks = row.cells.map((cell) => CELL_STATES_WORST_FIRST.indexOf(cell.state));
  return Math.min(CELL_STATES_WORST_FIRST.length, ...ranks.filter((rank) => rank >= 0));
}

/** Returns the v3 caption parts of the members of `joined` that reach the cell at `index`. */
function memberFindings(joined: JoinedRow, members: readonly Row[], index: number): FindingPart[] {
  const reaching = joined.cells[index]?.reaching ?? [];
  return members.flatMap((member) => {
    const cell = member.cells[index];
    return cell === undefined || !reaching.includes(member.id) ? [] : findingParts(member, cell);
  });
}

/** Returns the matrix row of a joined row, whose cells read the members' rows. */
function joinedRow(document: ComplianceDocument, joined: JoinedRow): MatrixRow {
  const members = memberRows(document, joined);
  return {
    key: `joined ${joined.group}`,
    id: joined.group,
    section: joined.section,
    trial: false,
    name: joined.title,
    checker: joinedChecker(joined, members),
    rows: members,
    joined,
    ids: membersLine(joined),
    cells: document.repositories.map((column, index) => ({
      ...joinedCell(joined, members, index, column),
      caption: null,
      finding: null,
      // Each reaching member's v3 caption parts, so the key under the
      // matrix explains the captions the joined cell shows.
      findings: memberFindings(joined, members, index),
    })),
  };
}

/**
 * Returns every row of the matrix, in the document's order of sections.
 * Joined rows come first in their section, in the config's order, as
 * artboard 66 lists Toolchains above Documentation budgets. The other
 * measured rules list the worst first, as artboard 54 lists its failing
 * rules above its stale ones and those above the current ones, and keep the
 * document's order between rows of one state. Each joined row in the
 * document takes the place of its members, drawn first in its section,
 * unless `joined` is false, as for the Failing and Stale lists, which name
 * each rule.
 */
export function matrixRows(
  document: ComplianceDocument,
  { joined = true }: { readonly joined?: boolean } = {},
): MatrixRow[] {
  const joins = joined ? (document.joined ?? []) : [];
  const drawn = new Set(joins.flatMap((each) => each.members));
  const own = document.rows.filter((row) => !(row.source === "imposed" && drawn.has(row.id)));
  const suites = own.filter((row) => row.section === "suite");
  const joinedIn = (section: Section) =>
    joins.filter((each) => each.section === section).map((each) => joinedRow(document, each));
  const ownIn = (section: Section) =>
    own.filter((row) => row.section === section).map((row) => ruleRow(document, row));
  const rules = (section: Section) => [...joinedIn(section), ...ownIn(section)];
  const measured = ownIn("measured");
  const ranks = new Map(measured.map((row) => [row.key, worstRank(row)]));
  return [
    ...joinedIn("measured"),
    ...measured.sort((a, b) => (ranks.get(a.key) ?? 0) - (ranks.get(b.key) ?? 0)),
    ...rules("zero"),
    ...joins.filter((each) => each.section === "suite").map((each) => joinedRow(document, each)),
    ...suiteRows(document, suites),
    ...rules("written"),
  ];
}
