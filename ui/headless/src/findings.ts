// What a rule that rules/report/v3 measures found, in the words of artboard
// 72: a pattern rule's matches, a tree rule's docs over their level, too deep
// or unlinked, an exists rule's missing file and a contains rule's lacking
// expressions. Each failing cell has a caption under its chip, a sentence
// for the Failing and Trial lists, and a line for a repository's page.
import { counted } from "@crumbkit/ui/a11y";
import type { Cell, Row, RuleFacts } from "./document.ts";
import { checkerField, checkKind, code, mono, numberWord, type Phrase, phrase } from "./words.ts";

/** The kinds of caption a v3 failing cell has, in the order the key under the matrix lists them. */
export const FINDING_KINDS = [
  "matches",
  "missing",
  "unlinked",
  "over_level",
  "too_deep",
  "lacking",
] as const;

/** One kind of v3 caption. */
export type FindingKind = (typeof FINDING_KINDS)[number];

/** What each kind of caption means, as the key under the matrix says it (artboard 72). */
const FINDING_MEANINGS: Readonly<Record<FindingKind, string>> = {
  matches: "A pattern rule found its text in the files it reads.",
  missing: "An exists rule found no file at any path it looks for.",
  unlinked: "Docs that no link from DOCS.md or a doc under it reaches.",
  over_level: "A doc holds more words than its level allows.",
  too_deep: "A doc sits below the last level of the docs tree.",
  lacking: "A contains rule's files lack an expression it asks for.",
};

/**
 * Returns what a caption of `kind` means, naming the docs tree's last level
 * from `row`'s checker when it lists its levels, and naming a contains rule
 * when `row`, the first row of a missing caption, is one.
 */
export function findingMeaning(kind: FindingKind, row: Row | undefined): string {
  if (kind === "missing" && row !== undefined && checkKind(row.checker) === "contains") {
    return "A contains rule found no file at any path it looks for.";
  }
  const levels = row?.checker?.levels;
  if (kind === "too_deep" && Array.isArray(levels)) {
    return `A doc sits below level ${levels.length} of the docs tree.`;
  }
  return FINDING_MEANINGS[kind];
}

/** Returns a path from a repository's root as the pages name it, without its leading slash. */
function fileName(path: string): string {
  return path.replace(/^\//, "");
}

/** How many of each list a report gave, counting those it left out. */
function counts(facts: RuleFacts) {
  const { omitted } = facts;
  return {
    matches: facts.findings.length + omitted.findings,
    overLevel: facts.over_level.length + omitted.over_level,
    tooDeep: facts.too_deep.length + omitted.too_deep,
    unreached: facts.unreached.length + omitted.unreached,
    broken: facts.broken_links.length + omitted.broken_links,
    lacking: facts.lacking.length + omitted.lacking,
  };
}

/** Returns the kind of a failing cell's v3 caption, or null for a cell whose result v3 did not add. */
export function findingKind(row: Row, cell: Cell): FindingKind | null {
  const facts = cell.facts;
  if (cell.state !== "failing" || facts === null) return null;
  switch (cell.result) {
    case "matched":
      return "matches";
    case "missing":
      return "missing";
    case "unlinked":
      return "unlinked";
    case "lacking":
      return "lacking";
    case "over": {
      if (checkKind(row.checker) !== "tree") return null;
      return counts(facts).overLevel > 0 ? "over_level" : "too_deep";
    }
    default:
      return null;
  }
}

/** A failing v3 cell's kind of caption and the facts it reads. */
interface Found {
  readonly kind: FindingKind;
  readonly facts: RuleFacts;
}

/** Returns a failing v3 cell's kind of caption with its facts, or null for any other cell. */
function found(row: Row, cell: Cell): Found | null {
  const kind = findingKind(row, cell);
  return kind === null || cell.facts === null ? null : { kind, facts: cell.facts };
}

/** One part of a failing v3 cell's caption: its kind and its words, such as "1 too deep". */
export interface FindingPart {
  readonly kind: FindingKind;
  readonly caption: string;
}

/** Returns the words of one kind of caption from `facts`. */
function partCaption(kind: FindingKind, facts: RuleFacts): string {
  const count = counts(facts);
  switch (kind) {
    case "matches":
      return counted(count.matches, "match", "matches");
    case "missing":
      return "missing";
    case "unlinked":
      return `${count.unreached + count.broken} unlinked`;
    case "over_level":
      return `${count.overLevel} over level`;
    case "too_deep":
      return `${count.tooDeep} too deep`;
    case "lacking":
      return `${count.lacking} lacking`;
  }
}

/**
 * Returns each part of a failing v3 cell's caption, or none for any other
 * cell. A tree rule gives one part for each kind of problem it reports, in
 * the order the repository page's measured line uses: docs over their level,
 * docs too deep, then unlinked docs. The key under the matrix keeps artboard
 * 72's order, FINDING_KINDS, which puts unlinked docs first.
 */
export function findingParts(row: Row, cell: Cell): FindingPart[] {
  const finding = found(row, cell);
  if (finding === null) return [];
  const { kind, facts } = finding;
  if (checkKind(row.checker) !== "tree") return [{ kind, caption: partCaption(kind, facts) }];
  const count = counts(facts);
  const kinds: FindingKind[] = [
    ...(count.overLevel > 0 ? (["over_level"] as const) : []),
    ...(count.tooDeep > 0 ? (["too_deep"] as const) : []),
    ...(count.unreached + count.broken > 0 ? (["unlinked"] as const) : []),
  ];
  return (kinds.length === 0 ? [kind] : kinds).map((each) => ({
    kind: each,
    caption: partCaption(each, facts),
  }));
}

/** Returns a failing v3 cell's caption, such as "2 matches" or "1 over level, 1 too deep", or null for any other cell. */
export function findingCaption(row: Row, cell: Cell): string | null {
  const parts = findingParts(row, cell);
  return parts.length === 0 ? null : parts.map((part) => part.caption).join(", ");
}

/**
 * Returns a pattern rule's sentence: its first match's file and line, then
 * the matched text when the rule quotes `pattern`, which the build keeps only
 * then. Board's `match-only` hides only the expression; Flightdeck hides the
 * matched text too, and the sentence says so in place of the text.
 */
function matchedPhrase(row: Row, facts: RuleFacts): Phrase {
  const first = facts.findings[0];
  const count = counts(facts).matches;
  if (first === undefined) return [`The rule matched ${counted(count, "time")}.`];
  const at = phrase(mono(fileName(first.file)), ` line ${first.line}`);
  const rest = count <= 1 ? "" : `, and ${count - 1} more ${count === 2 ? "match" : "matches"}`;
  if (first.text !== null) return phrase(at, ": ", code(first.text), `${rest}.`);
  const hidden =
    checkerField(row.checker, "quote") === "match-only"
      ? " The rule quotes match-only, which hides only its expression, and this page shows matched text only for a rule that quotes pattern."
      : "";
  return phrase(at, `${rest}.${hidden}`);
}

/** Returns an exists rule's sentence: the paths it looks for, when the report names them. */
function missingPhrase(row: Row): Phrase {
  const paths = row.paths ?? [];
  if (paths.length === 0) return ["No file at any path the rule looks for."];
  return phrase(
    "No file at ",
    ...paths.flatMap((path, at) => [at === 0 ? "" : " or ", mono(fileName(path))]),
    ".",
  );
}

/** Returns a tree rule's sentence about its unlinked docs, or about a broken link when none is unlinked. */
function unlinkedPhrase(facts: RuleFacts): Phrase {
  const count = counts(facts);
  const first = facts.unreached[0];
  if (first !== undefined) {
    if (count.unreached === 1)
      return phrase(mono(fileName(first)), " is not linked from the tree.");
    return phrase(
      `${count.unreached} docs are not linked from the tree. The first is `,
      mono(fileName(first)),
      ".",
    );
  }
  const link = facts.broken_links[0];
  if (link === undefined) return ["A doc is not linked from the tree."];
  const rest = count.broken - 1;
  const others =
    rest <= 0 ? "" : ` ${counted(rest, "more link")} ${rest === 1 ? "is" : "are"} broken.`;
  return phrase(
    mono(fileName(link.file)),
    ` line ${link.line} links to `,
    mono(link.target),
    `, which is missing.${others}`,
  );
}

/** Returns a tree rule's sentence about its first doc over its level, or its first doc too deep. */
function treePhrase(row: Row, facts: RuleFacts, kind: "over_level" | "too_deep"): Phrase {
  const unit = checkerField(row.checker, "unit") ?? "words";
  const over = facts.over_level[0];
  if (kind === "over_level" && over !== undefined) {
    return phrase(
      mono(fileName(over.file)),
      ` is a level ${over.level} doc, over the ${numberWord(over.max)} ${unit} level ${over.level} allows.`,
    );
  }
  const deep = facts.too_deep[0];
  if (deep === undefined) return ["A doc is over its level."];
  const levels = row.checker?.levels;
  const last = Array.isArray(levels) ? `, and the tree stops at level ${levels.length}` : "";
  return phrase(mono(fileName(deep.file)), ` is at level ${deep.level}${last}.`);
}

/** Returns a contains rule's sentence: the first expression its files lack, by its line. */
function lackingPhrase(facts: RuleFacts): Phrase {
  const lack = facts.lacking[0];
  if (lack === undefined) return ["The files lack an expression the rule asks for."];
  const where = ` the expression on line ${lack.line} of the rule's pattern file.`;
  const file = lack.files[0];
  if (file === undefined) return [`No file holds${where}`];
  const others = lack.files.length + lack.omitted - 1;
  const and = others <= 0 ? "" : ` and ${counted(others, "more file")}`;
  return phrase(mono(fileName(file)), `${and} ${others <= 0 ? "lacks" : "lack"}${where}`);
}

/** Returns a failing v3 cell's sentence, or null for any other cell. */
export function findingPhrase(row: Row, cell: Cell): Phrase | null {
  const finding = found(row, cell);
  if (finding === null) return null;
  const { kind, facts } = finding;
  switch (kind) {
    case "matches":
      return matchedPhrase(row, facts);
    case "missing":
      return missingPhrase(row);
    case "unlinked":
      return unlinkedPhrase(facts);
    case "over_level":
    case "too_deep":
      return treePhrase(row, facts, kind);
    case "lacking":
      return lackingPhrase(facts);
  }
}

/** The results each v3 checker writes; any other result says nothing about what the rule found. */
const V3_RESULTS: Readonly<Record<string, readonly string[]>> = {
  pattern: ["within", "matched"],
  tree: ["within", "over", "unlinked"],
  exists: ["within", "missing"],
  contains: ["within", "missing", "lacking"],
};

/**
 * Returns what a repository's page shows a v3 rule measured, or null for a
 * rule of another checker. A result its checker does not write, such as one
 * a later Board adds, reads as not readable, so the page never says such a
 * rule passed.
 */
export function findingMeasured(row: Row, cell: Cell): Phrase | null {
  const facts = cell.facts;
  if (facts === null) return null;
  const kind = checkKind(row.checker);
  const results = V3_RESULTS[kind];
  if (results === undefined) return null;
  // A rules/report/v2 report, from Board 0.1.9 or earlier, lists a pattern
  // rule as written and measures nothing, which reads as Flightdeck 0.5 drew
  // it. The build reads v2 only until the owner's board runs Board 0.1.10.
  if (cell.result === "written") return ["written"];
  if (cell.result === null || !results.includes(cell.result)) {
    return [`not readable: result ${cell.result ?? "none"}`];
  }
  const count = counts(facts);
  switch (kind) {
    case "pattern": {
      const first = facts.findings[0];
      if (first === undefined) return ["no match"];
      return phrase(
        `${counted(count.matches, "match", "matches")}: `,
        mono(fileName(first.file)),
        ` line ${first.line}`,
      );
    }
    case "tree": {
      const parts = [
        count.overLevel > 0 ? `${count.overLevel} over level` : null,
        count.tooDeep > 0 ? `${count.tooDeep} too deep` : null,
        count.unreached + count.broken > 0 ? `${count.unreached + count.broken} unlinked` : null,
      ].filter((part) => part !== null);
      return [parts.length === 0 ? "every doc within its level" : parts.join(", ")];
    }
    case "exists":
      return [cell.result === "missing" ? "missing" : "found"];
    case "contains":
      if (cell.result === "missing") return ["missing"];
      return [count.lacking === 0 ? "every expression found" : `${count.lacking} lacking`];
    default:
      return null;
  }
}
