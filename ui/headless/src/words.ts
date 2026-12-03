// The words the compliance pages show: each state's word, ages, numbers,
// times and checkers. Every page module builds its text from these, so one
// state reads the same on every page.
import type { CellState, Checker, ReportState } from "./document.ts";

/** The code of a column whose repository has no report file. */
export const NO_REPORT = "flightdeck::compliance::no_report";

/** The code of a column whose report file is not a report the build reads. */
export const INVALID_REPORT = "flightdeck::compliance::invalid_report";

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Returns an age in the largest whole unit, such as "4 min", "3 h" or "9 d". */
export function ageWord(seconds: number): string {
  if (seconds >= DAY) return `${Math.floor(seconds / DAY)} d`;
  if (seconds >= HOUR) return `${Math.floor(seconds / HOUR)} h`;
  if (seconds >= MINUTE) return `${Math.floor(seconds / MINUTE)} min`;
  return "under 1 min";
}

/** Returns whole days in words, such as "1 day" or "9 days". */
export function daysWord(seconds: number): string {
  const days = Math.floor(seconds / DAY);
  return days === 1 ? "1 day" : `${days} days`;
}

/** Whether `seconds` is under a day. */
export function underADay(seconds: number): boolean {
  return seconds < DAY;
}

const numbers = new Intl.NumberFormat("en-US");

/** Returns a whole number with its thousands grouped, such as "1,184". */
export function numberWord(value: number): string {
  return numbers.format(value);
}

const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

/** Returns an RFC 3339 time as its hour and day in UTC, such as "06:00 UTC on 25 November 2026". */
export function moment(iso: string): string {
  const at = new Date(iso);
  const hours = String(at.getUTCHours()).padStart(2, "0");
  const minutes = String(at.getUTCMinutes()).padStart(2, "0");
  const month = MONTHS[at.getUTCMonth()] ?? "";
  return `${hours}:${minutes} UTC on ${at.getUTCDate()} ${month} ${at.getUTCFullYear()}`;
}

/** Returns an RFC 3339 time's day and month in UTC, such as "16 November". */
export function dayWord(iso: string): string {
  const at = new Date(iso);
  return `${at.getUTCDate()} ${MONTHS[at.getUTCMonth()] ?? ""}`;
}

/**
 * Returns how often a job runs, from its interval in hours: "every hour",
 * "every 6 hours", "daily", "every 2 days", "weekly", or "every 30 hours"
 * for an interval that is not whole days.
 */
export function cadenceWord(hours: number): string {
  if (hours === 1) return "every hour";
  if (hours === 24) return "daily";
  if (hours === 168) return "weekly";
  if (hours % 24 === 0) return `every ${hours / 24} days`;
  return `every ${hours} hours`;
}

/** Returns an RFC 3339 time in UTC as a short line names it, such as "25 Nov 2026, 06:00 UTC". */
export function shortMoment(iso: string): string {
  const at = new Date(iso);
  const hours = String(at.getUTCHours()).padStart(2, "0");
  const minutes = String(at.getUTCMinutes()).padStart(2, "0");
  const month = (MONTHS[at.getUTCMonth()] ?? "").slice(0, 3);
  return `${at.getUTCDate()} ${month} ${at.getUTCFullYear()}, ${hours}:${minutes} UTC`;
}

/** Returns an RFC 3339 time in UTC as its day, month and clock, such as "29 Nov 03:18". */
export function dayClock(iso: string): string {
  const at = new Date(iso);
  const hours = String(at.getUTCHours()).padStart(2, "0");
  const minutes = String(at.getUTCMinutes()).padStart(2, "0");
  const month = (MONTHS[at.getUTCMonth()] ?? "").slice(0, 3);
  return `${at.getUTCDate()} ${month} ${hours}:${minutes}`;
}

/**
 * Returns the words after the imposed set's commit that say where it came
 * from: ", the rules commit of the newest report" when the newest report
 * named it (artboard 75), and nothing when `--rules-commit` did or there is
 * no commit.
 */
export function commitSource(imposed: {
  readonly commit: string | null;
  readonly commit_from: "flag" | "newest_report" | null;
}): string {
  return imposed.commit !== null && imposed.commit_from === "newest_report"
    ? ", the rules commit of the newest report"
    : "";
}

/** Returns a commit's first seven characters, as Git abbreviates it. */
export function shortCommit(sha: string): string {
  return sha.slice(0, 7);
}

/** Returns the last segment of a path or a repository's name, such as "file-size" or "app". */
export function shortName(path: string): string {
  const parts = path.split("/").filter((part) => part !== "");
  return parts.at(-1) ?? path;
}

/** Returns the part of a suite's path after a repository's short name, such as "rust-standard", or null for a path of no repository's suite. */
export function suitePattern(id: string, shortNames: readonly string[]): string | null {
  const name = id.startsWith("/suites/") ? id.slice("/suites/".length) : null;
  if (name === null) return null;
  // The longest name first, so `api-gateway-review` is api-gateway's and not api's.
  const owner = [...shortNames]
    .sort((a, b) => b.length - a.length)
    .find((short) => name.startsWith(`${short}-`));
  return owner === undefined ? null : name.slice(owner.length + 1);
}

/**
 * Orders two dotted versions, such as "1.9.8" and "1.100.0", by each number
 * in turn, so 1.90.0 comes before 1.100.0. A version with fewer parts comes
 * first when the others are equal, and a part that is no number orders as text.
 */
export function compareVersions(a: string, b: string): number {
  const left = a.split(".");
  const right = b.split(".");
  for (let at = 0; at < Math.max(left.length, right.length); at += 1) {
    const x = left[at];
    const y = right[at];
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    const order = /^\d+$/.test(x) && /^\d+$/.test(y) ? Number(x) - Number(y) : x.localeCompare(y);
    if (order !== 0) return order;
  }
  return 0;
}

/** The words a path writes in lower case that a sentence spells with capitals, as names of languages and tools. */
const PROPER: Readonly<Record<string, string>> = {
  typescript: "TypeScript",
  javascript: "JavaScript",
  python: "Python",
  rust: "Rust",
  node: "Node",
  terraform: "Terraform",
  ios: "iOS",
};

/** Returns `words` with each word that names a language or a tool spelled as people write it, such as "Python". */
export function properWords(words: string): string {
  return words
    .split(" ")
    .map((word) => PROPER[word] ?? word)
    .join(" ");
}

/** Returns a rule's name for people: its requirement without the full stop, or its path. */
export function rowName(row: { readonly id: string; readonly requirement: string | null }): string {
  if (row.requirement === null || row.requirement.trim() === "") return row.id;
  return row.requirement.trim().replace(/\.$/, "");
}

/** Returns the word a cell's chip shows. A column with no report says so in each of its cells. */
export function cellWord(state: CellState, code: string | null): string {
  switch (state) {
    case "failing":
      return "failing";
    case "stale":
      return "stale";
    case "not_readable":
      if (code === NO_REPORT) return "no report";
      if (code === INVALID_REPORT) return "invalid report";
      return "not readable";
    case "current":
      return "current";
    case "written":
      return "written";
    case "absent":
      return "–";
  }
}

/** Returns the word a screen reader speaks for a cell's state, which for an absent cell is not a dash. */
export function spokenState(state: CellState, code: string | null): string {
  return state === "absent" ? "does not apply" : cellWord(state, code);
}

/** Returns the word a repository's report state shows. */
export function reportWord(report: ReportState): string {
  switch (report) {
    case "current":
      return "current";
    case "stale":
      return "stale";
    case "no_report":
      return "no report";
    case "invalid_report":
      return "invalid report";
  }
}

/** Returns a checker's field as text, or null when it is missing or not text or a number. */
export function checkerField(checker: Checker | null, field: string): string | null {
  const value = checker?.[field];
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  return null;
}

/** Returns a checker's numeric field, or null. */
export function checkerNumber(checker: Checker | null, field: string): number | null {
  const value = checker?.[field];
  return typeof value === "number" ? value : null;
}

/** Returns the kind of check a checker runs, or "written" for a rule with none. */
export function checkKind(checker: Checker | null): string {
  return checkerField(checker, "check") ?? "written";
}

/** Returns a budget's unit, such as "words" or "bytes per file". */
export function budgetUnit(checker: Checker | null): string {
  const unit = checkerField(checker, "unit") ?? "units";
  const per = checkerField(checker, "per");
  return per === null ? unit : `${unit} per ${per}`;
}

/**
 * Returns what a checker checks, such as "budget · words". The long form,
 * which the Rules page and a repository's page show, adds the limit, such as
 * "budget · words · max 1,000".
 */
export function checkerWord(checker: Checker | null, long: boolean): string {
  const kind = checkKind(checker);
  switch (kind) {
    case "budget": {
      const max = checkerNumber(checker, "max");
      const base = `budget · ${budgetUnit(checker)}`;
      return long && max !== null ? `${base} · max ${numberWord(max)}` : base;
    }
    case "version": {
      const atLeast = checkerField(checker, "at_least");
      return long && atLeast !== null ? `version · at least ${atLeast}` : "version";
    }
    case "zero": {
      const days = checkerNumber(checker, "within_days");
      return days === null ? "zero" : `zero · within ${days} d`;
    }
    case "judged": {
      const rubric = checkerField(checker, "rubric");
      return long && rubric !== null ? `judged · ${rubric}` : "judged";
    }
    case "pattern": {
      // The short form names match-only, after which the pages hide a
      // finding's text, as artboard 72 draws it.
      const quote = checkerField(checker, "quote");
      if (quote === "match-only") return "pattern · match-only";
      return long && quote !== null ? `pattern · ${quote}` : "pattern";
    }
    case "tree":
      return "doc tree";
    case "exists":
    case "contains":
    case "written":
      return kind;
    default:
      return `unknown checker ${kind}`;
  }
}

/**
 * A piece of a sentence: plain words, a path, commit or measure that the
 * pages set in the mono face, as the artboards do inside notes, or text a
 * pattern rule matched, which the pages set as code (artboard 72).
 */
export type Piece = string | { readonly mono: string } | { readonly code: string };

/** A sentence in pieces, which a page draws with its mono pieces in the mono face. */
export type Phrase = readonly Piece[];

/** Returns a piece the pages set in the mono face. */
export function mono(text: string): Piece {
  return { mono: text };
}

/** Returns a piece the pages set as code, such as the text a pattern rule matched. */
export function code(text: string): Piece {
  return { code: text };
}

/**
 * A file or folder name inside a sentence: an optional run of folders, then
 * a name with an extension of two to five characters that starts with a
 * letter, such as AGENTS.md or src/main.rs, a dotfile such as .nvmrc, or a
 * folder with its trailing slash, such as docs/. A version such as 22.12,
 * an abbreviation such as e.g., words joined by a slash and a sentence's
 * full stop do not match. This is a heuristic over prose; a requirement
 * that writes a name some other way stays in the body face.
 */
const FILE_NAME =
  /(?<![\w./-])((?:[\w-]+\/)*(?:[\w-]+\.[A-Za-z][A-Za-z0-9]{1,4}|\.[A-Za-z][\w-]*)|(?:[\w.-]+\/)+)(?![\w/-])/g;

/** Returns a requirement with its file and folder names in the mono face, as artboard 71 sets them. */
export function requirementPhrase(text: string): Phrase {
  const parts: Piece[] = [];
  let at = 0;
  for (const match of text.matchAll(FILE_NAME)) {
    parts.push(text.slice(at, match.index), mono(match[0]));
    at = match.index + match[0].length;
  }
  parts.push(text.slice(at));
  return phrase(...parts);
}

/** Returns pieces and phrases as one phrase, with neighbouring words joined and empty words dropped. */
export function phrase(...parts: readonly (Piece | Phrase)[]): Phrase {
  const out: Piece[] = [];
  const flat = parts.flatMap((part): readonly Piece[] =>
    typeof part === "string" || "mono" in part || "code" in part ? [part] : part,
  );
  for (const piece of flat) {
    const last = out.at(-1);
    if (piece === "") continue;
    if (typeof piece === "string" && typeof last === "string") out[out.length - 1] = last + piece;
    else out.push(piece);
  }
  return out;
}

/** Returns a phrase as one string, for a screen reader and for a page that draws it in one face. */
export function phraseText(phrase: Phrase): string {
  return phrase
    .map((piece) => {
      if (typeof piece === "string") return piece;
      return "mono" in piece ? piece.mono : piece.code;
    })
    .join("");
}

/** Joins phrases as a sentence joins names: "a", "a and b", "a, b and c". */
export function andPhrase(phrases: readonly Phrase[]): Phrase {
  return phrase(
    ...phrases.flatMap((each, at) => {
      if (at === 0) return [each];
      return [at === phrases.length - 1 ? " and " : ", ", each];
    }),
  );
}

/** Joins names as a sentence does: "a", "a and b", "a, b and c". */
export function andList(names: readonly string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names.at(-1) ?? ""}`;
}
