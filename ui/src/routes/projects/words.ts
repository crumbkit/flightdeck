import type { Action, Question, Status, Step, Task } from "@/api/projects";
import { shownLine } from "@/lib/shell";

// The words of the project pages: counts, times, where a record lives, the
// command each button runs, and the headlines of the section pages. Every
// count comes from Board's reply; nothing here stores anything.

/** Returns `count` and the word `one`, or `many` when `count` is not 1. */
export function counted(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** Joins `parts` as English does: `a`, `a and b`, `a, b and c`. */
export function joined(parts: string[]): string {
  if (parts.length <= 1) {
    return parts.join("");
  }
  return `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`;
}

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** Returns the day of `iso` as `22 Nov`, in UTC, or the text itself when it is no time. */
export function dayOf(iso: string): string {
  const time = Date.parse(iso);
  if (Number.isNaN(time)) {
    return iso;
  }
  const date = new Date(time);
  return `${date.getUTCDate()} ${months[date.getUTCMonth()]}`;
}

/** Returns the number of the local calendar day of `time`, counted from 1970. */
function dayNumber(time: number): number {
  const date = new Date(time);
  return Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000);
}

/**
 * Returns how long before `now` the time `iso` was: `20 s ago`, `12 min
 * ago`, `3 h ago`, then by local calendar days past 12 hours: `yesterday`,
 * `3 days ago`, or its day past a week.
 */
export function ago(iso: string, now: number): string {
  const time = Date.parse(iso);
  if (Number.isNaN(time)) {
    return iso;
  }
  const seconds = Math.max(0, Math.round((now - time) / 1000));
  if (seconds < 60) {
    return `${seconds} s ago`;
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.floor(minutes / 60);
  const days = dayNumber(now) - dayNumber(time);
  if (hours < 12 || days <= 0) {
    return `${hours} h ago`;
  }
  if (days === 1) {
    return "yesterday";
  }
  return days < 7 ? `${days} days ago` : dayOf(iso);
}

/** Returns how long a question has waited, such as `waiting 26 h`, and whether past a day. */
export function waited(iso: string, now: number): { words: string; long: boolean } {
  const time = Date.parse(iso);
  const hours = Number.isNaN(time) ? 0 : Math.max(0, Math.floor((now - time) / 3_600_000));
  if (hours < 1) {
    return { words: "waiting under 1 h", long: false };
  }
  return { words: `waiting ${hours} h`, long: hours >= 24 };
}

/** Returns a project's name from its record's path, such as `crumbverse` for `/projects/crumbverse.md`. */
export function nameOf(path: string): string {
  return (path.split("/").at(-1) ?? path).replace(/\.md$/, "");
}

/** Returns the Board filter's label of a board's mount: `personal` for the board itself. */
export function boardLabel(board: string): string {
  return board === "/" ? "personal" : (board.split("/").at(-1) ?? board);
}

/** Returns the words a realm's card says about the board that holds it. */
export function boardCaption(board: string): string {
  return board === "/" ? "personal board" : `${boardLabel(board)} board, nested in personal`;
}

/** Returns the folder a task lives in: its path before `/tasks/`, or `/tasks`. */
export function livesIn(path: string): string {
  const at = path.indexOf("/tasks/");
  if (at <= 0) {
    return "/tasks";
  }
  return path.slice(0, at);
}

/** Returns the mount name in a path such as `/repos/notes-shared/tasks/x.md`, or null. */
export function mountNameOf(path: string): string | null {
  return /^\/repos\/([^/]+)\//.exec(path)?.[1] ?? null;
}

/** The chip tone of each project status. */
export const statusTone: Record<Status, "blue" | "grey" | "green" | "red"> = {
  active: "blue",
  paused: "grey",
  done: "green",
  dropped: "red",
};

/**
 * Returns the command that `action` runs, as a person would type it, which
 * a button's title and its confirmation show. The server runs the same
 * words after the board's own and before `--json --no-input`, with two
 * parts filled in that only it knows: Remove from project names each root
 * task the project keeps, which it reads from Board when it runs, and Claim
 * it names the login name of the person who started flightdeck.
 */
export function commandOf(action: Action): string[] {
  switch (action.action) {
    case "answer": {
      const words = action.words?.trim() ? [`--words=${action.words}`] : [];
      return [
        "board",
        "plans",
        "answer",
        "--path",
        action.question,
        "--option",
        action.option,
        ...words,
      ];
    }
    case "remove_task":
      return [
        "board",
        "projects",
        "edit",
        "--path",
        action.project,
        "--tasks",
        `<every root task but ${action.task}>`,
      ];
    case "claim":
      return ["board", "tasks", "claim", "--path", action.task, "--person=<your login name>"];
  }
}

/** Returns the command of `action` as one line, each word quoted as crumbkit quotes it. */
export function lineOf(action: Action): string {
  return shownLine(commandOf(action)).text;
}

/** Returns what a step's result says: the command that ran, or Board's code and words. */
export function stepWords(step: Step): string {
  const line = shownLine(step.argv).text;
  if (step.ok) {
    return `Ran ${line}.`;
  }
  const code = step.code === null ? "" : ` with ${step.code}`;
  const message = step.message === null ? "" : `: ${step.message}`;
  return `${line} failed${code}${message}. Nothing more ran.`;
}

/** Returns whether a task is open: readable and not done. */
export function isOpen(task: Task): boolean {
  return !task.missing && task.status !== "done";
}

/**
 * The Task tree page's headline, such as `board has 14 open tasks in 3
 * trees; 2 are claimed and 1 is blocked`.
 */
export function tasksHeadline(name: string, tasks: Task[]): string {
  const open = tasks.filter(isOpen);
  const trees = tasks.filter((task) => task.depth === 0 && !task.missing).length;
  const claimed = open.filter((task) => task.status === "claimed").length;
  const blocked = open.filter((task) => task.status === "blocked").length;
  const head = `${name} has ${counted(open.length, "open task", "open tasks")} in ${counted(trees, "tree", "trees")}`;
  const parts = [
    claimed > 0 ? `${claimed} ${claimed === 1 ? "is" : "are"} claimed` : null,
    blocked > 0 ? `${blocked} ${blocked === 1 ? "is" : "are"} blocked` : null,
  ].filter((part) => part !== null);
  return parts.length === 0 ? head : `${head}; ${joined(parts)}`;
}

/**
 * The Questions page's headline, such as `2 questions in board wait on
 * you; the oldest blocks /tasks/board-010-release.md`.
 */
export function questionsHeadline(name: string, questions: Question[]): string {
  if (questions.length === 0) {
    return `No question in ${name} waits on you`;
  }
  const head = `${counted(questions.length, "question", "questions")} in ${name} ${questions.length === 1 ? "waits" : "wait"} on you`;
  const oldest = [...questions].sort((a, b) => a.asked.localeCompare(b.asked))[0];
  if (oldest === undefined || oldest.blocks === null) {
    return head;
  }
  return `${head}; ${questions.length === 1 ? "it" : "the oldest"} blocks ${oldest.blocks}`;
}

/** What a section that Board could not fill reads: its state and what fills it. */
export type Gap = { state: string; fills: string };

/** What a section that Board's reply leaves out reads. */
const missing: Gap = {
  state: "not available",
  fills: "This Board's reply leaves the section out. A newer projects plugin sends it.",
};

/**
 * Returns how a section that Board returned as `{unavailable: code}` reads:
 * one that the reply leaves out, or a failure on this poll, for the section
 * named `what`, such as `questions`.
 */
export function gapOf(code: string, what: string): Gap {
  if (code === "flightdeck::projects::section_missing") {
    return missing;
  }
  const plugin = code.includes("::") ? code.split("::")[0] : "";
  return {
    state: "could not be read on this poll",
    fills:
      plugin === ""
        ? `Board could not read the ${what} on this poll.`
        : `Board's ${plugin} plugin failed, so this poll has no ${what}.`,
  };
}
