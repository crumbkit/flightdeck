import type { JourneyRun, RunStep, Shot } from "@/api/journeys";
import { type RecordStep, slug } from "./model";

// What the run views read from a run's evidence: each step's title from the
// journey, the run's summary line, why a frame has no picture, and where
// long output folds. The page draws; these only decide the words.

/** The lines of output a step shows before the rest folds. */
export const foldAt = 20;

/** A step's title from the journey, or null when the journey no longer has the step. */
export type Titles = Map<string, string>;

/**
 * Returns `text` with each `{name}` that `values` holds replaced by its
 * value, and any other placeholder kept as written.
 */
function fillIn(text: string, values: Record<string, string>): string {
  return text.replace(/\{([A-Za-z0-9_-]+)\}/g, (whole, name: string) => values[name] ?? whole);
}

/** Reads a `use:` line's values, such as `agent=ada`, by name. */
export function paramsOf(words: string): Record<string, string> {
  const params: Record<string, string> = {};
  for (const word of words.split(/\s+/)) {
    const pair = /^([^=\s]+)=(.*)$/.exec(word);
    if (pair?.[1] !== undefined && pair[2] !== undefined) {
      params[pair[1]] = pair[2].replace(/^"(.*)"$/, "$1");
    }
  }
  return params;
}

/**
 * Returns each step's title by its id, from the journey's own steps and
 * those of each shared steps record it uses, given by path in `shared`. A
 * shared step's heading takes the values its `use:` line gives, such as
 * `Sign in as {agent}` with `agent=ada`, and is found by the id the run
 * gives it, `sign-in-as-ada`, or by the heading's own slug.
 */
export function titlesOf(steps: RecordStep[], shared: Map<string, RecordStep[]>): Titles {
  const titles: Titles = new Map([
    ["before", "Before the steps"],
    ["after", "After the steps"],
  ]);
  const add = (list: RecordStep[], params: Record<string, string>, depth: number) => {
    for (const step of list) {
      if (step.kind === "step") {
        const title = fillIn(step.title, params);
        titles.set(step.id, title);
        titles.set(slug(title), title);
      } else if (depth < 8) {
        add(shared.get(step.path) ?? [], { ...params, ...paramsOf(step.params) }, depth + 1);
      }
    }
  };
  add(steps, {}, 0);
  return titles;
}

/**
 * Returns the title of the step `id`, with each value the run kept in
 * place of its `{name}`, or null when the journey no longer has the step.
 */
export function titleOf(titles: Titles, id: string, vars: Record<string, string>): string | null {
  const title = titles.get(id);
  return title === undefined ? null : fillIn(title, vars);
}

/** The steps a run took that are the journey's own, leaving out Before and After. */
export function ownSteps(run: JourneyRun): RunStep[] {
  return run.steps.filter((step) => step.id !== "before" && step.id !== "after");
}

/**
 * Returns each step's position in the run, counting from 1 and leaving out
 * Before and After, by its id. A step id that the run took more than once
 * has no single position and is left out.
 */
export function positionsOf(run: JourneyRun): Map<string, number> {
  const positions = new Map<string, number>();
  const repeated = new Set<string>();
  ownSteps(run).forEach((step, index) => {
    if (positions.has(step.id)) {
      repeated.add(step.id);
    }
    positions.set(step.id, index + 1);
  });
  for (const id of repeated) {
    positions.delete(id);
  }
  return positions;
}

/**
 * Returns the position in the run of a journey's or shared record's step,
 * whose heading takes `params` from its `use:` line, or null when the run
 * did not take it once.
 */
export function runNumber(
  positions: Map<string, number>,
  step: Extract<RecordStep, { kind: "step" }>,
  params: Record<string, string>,
): number | null {
  return positions.get(slug(fillIn(step.title, params))) ?? positions.get(step.id) ?? null;
}

/** Returns a number of bytes as `850 bytes`, `4.5 KB` or `1.2 MB`. */
export function sizeOf(bytes: number): string {
  if (bytes < 1000) {
    return `${bytes} bytes`;
  }
  if (bytes < 1_000_000) {
    return `${(bytes / 1000).toFixed(1)} KB`;
  }
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

/** Returns the whole seconds between two RFC 3339 times, or null when either is missing. */
export function secondsOf(started: string | null, finished: string | null): number | null {
  if (started === null || finished === null) {
    return null;
  }
  const span = Date.parse(finished) - Date.parse(started);
  return Number.isNaN(span) ? null : Math.max(0, Math.round(span / 1000));
}

/** Returns an RFC 3339 time as `22 Dec 03:04 UTC`, or the text as it came. */
export function shortTime(time: string | null): string {
  if (time === null) {
    return "time not recorded";
  }
  const parsed = /^\d{4}-(\d{2})-(\d{2})T(\d{2}:\d{2})/.exec(time);
  const months = [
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
  const month = parsed === null ? undefined : months[Number(parsed[1]) - 1];
  return parsed === null || month === undefined
    ? time
    : `${Number(parsed[2])} ${month} ${parsed[3]} UTC`;
}

/** The words of an outcome in the summary line. */
const outcomes: Record<string, string> = {
  pass: "passed",
  fail: "failed",
  error: "failed",
  skipped: "skipped",
};

/** Returns the bytes the run keeps, as `290.0 KB kept on this Mac, 3.1 KB committed`, or only what it committed when its folder is not on this Mac. */
function keptOf(run: JourneyRun): string {
  const committed = `${sizeOf(run.committed)} committed`;
  return run.kept_here === null
    ? committed
    : `${sizeOf(run.kept_here)} kept on this Mac, ${committed}`;
}

/** Returns the run's summary line, such as `passed · 22 Dec 03:04 UTC · 4 steps · 8 s · 4.5 KB committed`. */
export function summaryOf(run: JourneyRun, outcome: string): string {
  const count = ownSteps(run).length;
  const seconds = secondsOf(run.started, run.finished);
  return [
    outcomes[outcome] ?? outcome,
    shortTime(run.finished),
    `${count} ${count === 1 ? "step" : "steps"}`,
    seconds === null ? null : `${seconds} s`,
    keptOf(run),
  ]
    .filter((part) => part !== null)
    .join(" · ");
}

/**
 * Whether the records that name a run's steps are read: the journey and
 * each shared steps record it uses. Until all are read, a step without a
 * title may only be waiting for its record.
 */
export type Reading =
  | { kind: "reading" }
  | { kind: "read" }
  | { kind: "unread"; failures: { path: string; words: string }[] };

/**
 * Returns the note of a step that has no title, or null when it needs
 * none: it has a title, or its records are still being read. Once every
 * record is read, the step is no longer in the journey. When a record
 * could not be read, the note names that record, the step's own shared
 * record first, and says why.
 */
export function goneWords(step: RunStep, title: string | null, reading: Reading): string | null {
  if (title !== null || reading.kind === "reading") {
    return null;
  }
  if (reading.kind === "read") {
    return "This step is no longer in the journey.";
  }
  const failure = reading.failures.find((each) => each.path === step.source) ?? reading.failures[0];
  return failure === undefined
    ? null
    : `This step's title is not shown: ${failure.path} could not be read. ${failure.words}`;
}

/** One frame of the filmstrip: a step and its first screenshot, or none. */
export type Frame = { step: RunStep; number: number; shot: Shot | null };

/** Returns one frame for each of the run's own steps, numbered in the order the run took them. */
export function framesOf(run: JourneyRun): Frame[] {
  return ownSteps(run).map((step, index) => ({
    step,
    number: index + 1,
    shot: step.shots[0] ?? null,
  }));
}

/**
 * Returns why a frame shows no picture, as the sentence the large view
 * shows, or null when it has one to load.
 */
export function emptyWords(shot: Shot | null): string | null {
  if (shot === null) {
    return "No screenshot: this step has no shot: line.";
  }
  switch (shot.why) {
    case null:
      return null;
    case "no-folder":
      return "No screenshot on this Mac: Board keeps failed steps' screenshots only, and this run's folder is not here.";
    case "not-in-folder":
      return `No screenshot: ${shot.file} is not in the run folder.`;
    case "not-taken":
      return `No screenshot: the run found no ${shot.file} when the step ran.`;
    default:
      return `No screenshot (${shot.why}).`;
  }
}

/** The sentence of a picture that the server could not give, as when the board lacks a failed step's copy. */
export function unreadWords(shot: Shot): string {
  return `No screenshot: neither the board nor this Mac's run folder holds ${shot.file}.`;
}

/** Returns `text`'s lines and whether more than `foldAt` of them fold away. */
export function folding(text: string): { head: string; rest: number } {
  const lines = text.replace(/\n$/, "").split("\n");
  if (lines.length <= foldAt) {
    return { head: lines.join("\n"), rest: 0 };
  }
  return { head: lines.slice(0, foldAt).join("\n"), rest: lines.length - foldAt };
}

/** The mark of a verdict: ✓, ✗, ! or ?. */
export function markOf(verdict: string): string {
  switch (verdict) {
    case "pass":
      return "✓";
    case "fail":
      return "✗";
    case "blocked":
      return "!";
    default:
      return "?";
  }
}

/**
 * Returns the width and height that a PNG's header gives, from the picture
 * as a `data:` address, or null when it is not a PNG.
 */
export function pngSize(address: string): { width: number; height: number } | null {
  const base64 = /^data:image\/png;base64,(.{32})/.exec(address)?.[1];
  if (base64 === undefined) {
    return null;
  }
  let head: string;
  try {
    head = atob(base64);
  } catch {
    return null;
  }
  if (!head.startsWith("\x89PNG\r\n\x1a\n") || head.slice(12, 16) !== "IHDR") {
    return null;
  }
  const number = (at: number) =>
    ((head.charCodeAt(at) << 24) |
      (head.charCodeAt(at + 1) << 16) |
      (head.charCodeAt(at + 2) << 8) |
      head.charCodeAt(at + 3)) >>>
    0;
  return { width: number(16), height: number(20) };
}

/** One marker of the Steps bar: a step's number and title, and whether it passed, failed or did not run. */
export type Marker = { number: number; title: string; kind: "pass" | "fail" | "un" };

/** The words of a marker's kind. */
export const markerWords: Record<Marker["kind"], string> = {
  pass: "passed",
  fail: "failed",
  un: "not run",
};

/** Returns a step's marker kind: a step that did not pass or fail is not run. */
function kindOf(verdict: string | null | undefined): Marker["kind"] {
  if (verdict === "pass" || verdict === "fail") {
    return verdict;
  }
  return "un";
}

/**
 * Returns the Steps bar's markers: one for each of the run's own steps, in
 * the order the run took them, then one for each of the journey's steps
 * the run never reached, titled `unrun`. A step that was blocked, skipped
 * or not judged did not run to a verdict, so it counts as not run.
 */
export function barOf(run: JourneyRun, titles: Titles, unrun: string[]): Marker[] {
  const taken = ownSteps(run).map(
    (step): Omit<Marker, "number"> => ({
      title: titleOf(titles, step.id, run.vars) ?? step.id,
      kind: kindOf(step.verdict),
    }),
  );
  const rest = unrun.map((title): Omit<Marker, "number"> => ({ title, kind: "un" }));
  return [...taken, ...rest].map((marker, index) => ({ ...marker, number: index + 1 }));
}

/** Returns the Steps bar's line, such as `4 of 6 passed, failed at step 5, 1 not run`. */
export function barWords(markers: Marker[]): string {
  const passed = markers.filter((each) => each.kind === "pass").length;
  const failed = markers.find((each) => each.kind === "fail");
  const unrun = markers.filter((each) => each.kind === "un").length;
  return [
    `${passed} of ${markers.length} passed`,
    failed === undefined ? null : `failed at step ${failed.number}`,
    unrun === 0 ? null : `${unrun} not run`,
  ]
    .filter((part) => part !== null)
    .join(", ");
}
