// Trial rows (artboards 60, 61 and 62): an imposed rule under the config's
// trial folder, which the build marks `trial` and leaves out of every count.
// The pages list such rows apart, under an In trial heading, and word what
// they read beside the counted figures. A document with no trial row draws
// none of this, so its pages are artboard 46's.
import { counted } from "@crumbkit/ui/a11y";
import type {
  CellState,
  ComplianceDocument,
  Group,
  GroupCell,
  RepositoryColumn,
  Row,
  StateCounts,
} from "./document.ts";
import { andList, cellWord } from "./words.ts";

/** Whether a row is in trial. */
export function inTrial(row: { readonly trial?: boolean | undefined }): boolean {
  return row.trial === true;
}

/** Whether the document holds a row in trial. */
export function hasTrial(document: ComplianceDocument): boolean {
  return document.rows.some(inTrial);
}

/** The months as the In trial heading shortens them. */
const SHORT_MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
];

/** Returns an RFC 3339 time's day and short month in UTC, such as "28 Nov". */
function shortDay(iso: string): string {
  const at = new Date(iso);
  return `${at.getUTCDate()} ${SHORT_MONTHS[at.getUTCMonth()] ?? ""}`;
}

/** A readable report made before the trial rules, which holds none of them. */
export interface OlderReport {
  readonly name: string;
  /** The report's day, such as "28 Nov". */
  readonly day: string;
}

/**
 * Returns the readable reports that predate the trial rules: a report lists
 * each imposed rule it read, among its rules or as one that reaches no file,
 * so a report that names no trial row's rule at all read the set before the
 * trial rules were in it. Its column's trial cells are dashes.
 */
export function olderReports(document: ComplianceDocument): OlderReport[] {
  const trial = document.rows.filter(inTrial);
  if (trial.length === 0) return [];
  return document.repositories.flatMap((column, index) => {
    if (column.report !== "current" && column.report !== "stale") return [];
    // A report that read another rule set would not name the trial rules
    // however often it was fetched, so it is not called older.
    if (column.drift?.other_set === true) return [];
    const named = trial.some(
      (row) =>
        (row.cells[index]?.state ?? "absent") !== "absent" ||
        (column.drift?.not_reached.includes(row.id) ?? false),
    );
    if (named || column.generated === null) return [];
    return [{ name: column.name, day: shortDay(column.generated) }];
  });
}

/** Returns the In trial heading of the matrix, which names the reports older than the trial rules. */
export function trialHeading(older: readonly OlderReport[]): string {
  const only = older[0];
  if (only === undefined) {
    return "In trial · warns only, not counted in the headline, the tiles, the column counts or a group";
  }
  if (older.length === 1) {
    return `In trial · not counted · ${only.name}'s report is from ${only.day}, before the trial rules, so it shows none`;
  }
  const names = andList(older.map((report) => `${report.name} (${report.day})`));
  return `In trial · not counted · the reports of ${names} are from before the trial rules, so they show none`;
}

/** Returns the sentence of the Trial list that names the reports older than the trial rules, or null. */
export function olderSentence(older: readonly OlderReport[]): string | null {
  if (older.length === 0) return null;
  const names = older.map((report) => `${report.name} (${report.day})`).join(", ");
  return `Reports older than the trial rules: ${names}. Fetch again to see them.`;
}

/** Returns the trial counts' failing and stale figures, such as "11 failing, 2 stale", or "none failing". */
export function trialFigures(counts: StateCounts, separator: string): string {
  const parts = [
    ...(counts.failing > 0 ? [`${counts.failing} failing`] : []),
    ...(counts.stale > 0 ? [`${counts.stale} stale`] : []),
  ];
  return parts.length === 0 ? "none failing" : parts.join(separator);
}

/**
 * Returns the note under the headline, such as "11 trial checks fail and 2
 * are stale. Trial rules warn first and are left out of these counts."
 */
export function trialNote(counts: StateCounts): string {
  const { failing, stale } = counts;
  const staleVerb = stale === 1 ? "is" : "are";
  let said: string;
  if (failing > 0 && stale > 0) {
    said = `${counted(failing, "trial check")} ${failing === 1 ? "fails" : "fail"} and ${stale} ${staleVerb} stale`;
  } else if (failing > 0) {
    said = `${counted(failing, "trial check")} ${failing === 1 ? "fails" : "fail"}`;
  } else if (stale > 0) {
    said = `${counted(stale, "trial check")} ${staleVerb} stale`;
  } else {
    said = "No trial check fails or is stale";
  }
  return `${said}. Trial rules warn first and are left out of these counts.`;
}

/**
 * Returns the headline of a document with trial rows and no counted check
 * failing, such as "No counted check fails in 5 repositories, and none is
 * stale" or "No counted check fails in 3 repositories, and 1 has no current
 * report", over the repositories at `columns` and their `stale` cells.
 */
export function trialHeadline(
  document: ComplianceDocument,
  columns: readonly number[] = document.repositories.map((_, index) => index),
  stale: number = document.counts.stale,
): string {
  const reports = columns.flatMap((index) => {
    const column: RepositoryColumn | undefined = document.repositories[index];
    return column === undefined ? [] : [column.report];
  });
  const withReport = reports.filter((report) => report === "current" || report === "stale").length;
  const noReport = reports.filter(
    (report) => report === "no_report" || report === "invalid_report",
  ).length;
  const first = `No counted check fails in ${counted(withReport, "repository", "repositories")}`;
  const rest = [
    ...(stale > 0 ? [`${stale} ${stale === 1 ? "is" : "are"} stale`] : []),
    ...(noReport > 0 ? [`${noReport} ${noReport === 1 ? "has" : "have"} no current report`] : []),
  ];
  const last = rest.at(-1);
  if (last === undefined) return `${first}, and none is stale`;
  return [first, ...rest.slice(0, -1)].join(", ").concat(`, and ${last}`);
}

/** One group's cell in the roll-up of counted members. */
export interface RollUpCell {
  readonly repository: string;
  /** "state" for a counted state's chip, "trial" when only trial members reach, "absent" for a dash. */
  readonly kind: "state" | "trial" | "absent";
  /** The chip's or the cell's word: a state, "trial only" or "–". */
  readonly word: string;
  /** Under the word: "+1 trial", or the trial members' figures such as "8 failing"; null when there is none. */
  readonly caption: string | null;
  readonly spoken: string;
}

/** One group in the roll-up of counted members. */
export interface RollUpGroup {
  readonly id: string;
  readonly title: string;
  /** Such as "10 members, 8 in trial". */
  readonly members: string;
  readonly cells: readonly RollUpCell[];
}

/** The card of the groups that hold a trial member, rolled up over their counted members. */
export interface TrialRollUp {
  readonly heading: string;
  readonly caption: string;
  readonly groups: readonly RollUpGroup[];
  readonly note: string;
}

/** The states a trial members' caption names, worst first. */
const CAPTION_STATES: readonly CellState[] = [
  "failing",
  "stale",
  "not_readable",
  "current",
  "written",
];

/** Returns how many of a cell's trial members reach the repository. */
function reaching(counts: StateCounts): number {
  return CAPTION_STATES.reduce((sum, state) => sum + counts[state], 0);
}

/** Returns a group cell in the roll-up of counted members. */
function rollUpCell(group: Group, cell: GroupCell, readable: boolean): RollUpCell {
  const trial = cell.trial_counts ?? null;
  const reached = trial === null ? 0 : reaching(trial);
  if (cell.state !== "absent") {
    // A column with no report to read says so, as the matrix does.
    const word = readable ? cellWord(cell.state, null) : "no report";
    const caption = reached > 0 ? `+${reached} trial` : null;
    return {
      repository: cell.repository,
      kind: "state",
      word,
      caption,
      spoken: `${cell.repository}, ${group.title}: ${word}${caption === null ? "" : `, ${caption}`}`,
    };
  }
  if (trial !== null && reached > 0) {
    const caption = readable
      ? CAPTION_STATES.flatMap((state) =>
          trial[state] > 0 ? [`${trial[state]} ${cellWord(state, null)}`] : [],
        ).join(" · ")
      : `${reached} no report`;
    return {
      repository: cell.repository,
      kind: "trial",
      word: "trial only",
      caption,
      spoken: `${cell.repository}, ${group.title}: trial only, ${caption}`,
    };
  }
  return {
    repository: cell.repository,
    kind: "absent",
    word: "–",
    caption: null,
    spoken: `${cell.repository}, ${group.title}: does not apply`,
  };
}

/** Returns the roll-up card of the groups that hold a trial member, or null when none does. */
export function trialRollUp(document: ComplianceDocument): TrialRollUp | null {
  const trialIds = new Set(
    document.rows
      .filter((row: Row) => inTrial(row) && row.source === "imposed")
      .map((row) => row.id),
  );
  const readableNames = new Set(
    document.repositories
      .filter((column) => column.report === "current" || column.report === "stale")
      .map((column) => column.name),
  );
  const groups = document.groups.flatMap((group): RollUpGroup[] => {
    const inGroup = group.members.filter((member) => trialIds.has(member)).length;
    if (inGroup === 0) return [];
    return [
      {
        id: group.id,
        title: group.title,
        members: `${counted(group.members.length, "member")}, ${inGroup} in trial`,
        cells: group.cells.map((cell) =>
          rollUpCell(group, cell, readableNames.has(cell.repository)),
        ),
      },
    ];
  });
  const only = groups[0];
  if (only === undefined) return null;
  return {
    heading:
      groups.length === 1
        ? `Group roll-up · ${only.title}`
        : `Group roll-up · ${counted(groups.length, "group")} with trial members`,
    caption: "Counts only counted members",
    groups,
    note: 'A cell reads "trial only" when every member that reaches the repository is in trial.',
  };
}
