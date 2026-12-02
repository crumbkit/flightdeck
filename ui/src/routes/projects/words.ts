import type { Action, Change, Choice, Question, Status, Task } from "@/api/projects";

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

/**
 * Returns how long before `now` the time `iso` was: `20 s ago`, `12 min
 * ago`, `3 h ago`, `yesterday`, `3 days ago`, or its day past a week.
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
  if (hours < 24) {
    return `${hours} h ago`;
  }
  const days = Math.floor(hours / 24);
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
 * words after the board's own and before `--json --no-input`.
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
      return ["board", "projects", "edit", "--path", action.project, "--remove-task", action.task];
    case "merge":
      return ["board", "github", "merge", "--change", action.change];
    case "claim":
      return ["board", "tasks", "claim", "--path", action.task];
    case "start_change":
      return [
        "board",
        "changes",
        "start",
        "--mount",
        action.mount,
        "--task",
        action.task,
        `--title=${action.title}`,
      ];
    case "mount":
      return ["board", "mount", "add", "--repository", action.repository];
    case "next":
      return ["board", "changes", "next", "--path", action.change];
    case "open_checkout":
      return ["open", action.checkout];
  }
}

/** Returns the command of `action` as one line. */
export function lineOf(action: Action): string {
  return commandOf(action).join(" ");
}

/**
 * Returns the change whose plan the option approves, from the option's typed
 * `approves` field, such as `/changes/x` for `/changes/x/plans/r1.md`, or
 * null. A change that only the option's words mention is never approved.
 */
export function approvesOf(choice: Choice): string | null {
  if (choice.approves === null) {
    return null;
  }
  const at = choice.approves.indexOf("/plans/");
  return at === -1 ? choice.approves : choice.approves.slice(0, at);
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

/** Returns whether a change is ready to land: in land with nothing missing. */
export function readyToLand(change: Change): boolean {
  return change.phase === "land" && change.waits_on === null;
}

/** The Changes page's headline, such as `1 change is ready to land and 1 waits on your approval`. */
export function changesHeadline(changes: Change[]): string {
  const open = changes.filter((change) => change.phase !== "done");
  const landing = open.filter(readyToLand).length;
  const yours = open.filter((change) => change.owner).length;
  const parts = [
    landing > 0 ? `${counted(landing, "change is", "changes are")} ready to land` : null,
    yours > 0 ? `${yours} ${yours === 1 ? "waits" : "wait"} on your approval` : null,
  ].filter((part) => part !== null);
  if (parts.length === 0) {
    return open.length === 0
      ? "No change is open"
      : `${counted(open.length, "change is", "changes are")} open and none waits on you`;
  }
  return joined(parts);
}

/**
 * The Questions page's headline, such as `2 questions in board wait on
 * you; the oldest blocks the typed refs change`.
 */
export function questionsHeadline(
  name: string,
  questions: Question[],
  changes: Change[] | null,
): string {
  if (questions.length === 0) {
    return `No question in ${name} waits on you`;
  }
  const head = `${counted(questions.length, "question", "questions")} in ${name} ${questions.length === 1 ? "waits" : "wait"} on you`;
  const oldest = [...questions].sort((a, b) => a.asked.localeCompare(b.asked))[0];
  if (oldest === undefined || oldest.blocks === null) {
    return head;
  }
  const title = changes?.find((change) => change.path === oldest.blocks)?.title;
  const blocked = title === undefined ? oldest.blocks : shortName(title, oldest.question);
  return `${head}; ${questions.length === 1 ? "it" : "the oldest"} blocks ${blocked}`;
}

/** Returns the words of `text` in lower case, without punctuation. */
function wordsOf(text: string): string[] {
  return text
    .toLowerCase()
    .split(/[^a-z0-9.]+/)
    .map((word) => word.replace(/^\.+|\.+$/g, ""))
    .filter((word) => word !== "");
}

/**
 * Returns how a sentence names a change: `the <words> change`, from the
 * longest run of two or more words that the change's title and the
 * question share, such as `the typed refs change` for the title `A task
 * names its records in a typed refs list` and the question `Approve the
 * plan for typed refs on tasks?`. With no shared run it is the title, with
 * a leading article in lower case.
 *
 * RUST-10: a shared run of words is a guess at the change's short name;
 * Board prints no short name. Once a change record carries one, the
 * headline reads it from Board in place of this guess.
 */
export function shortName(title: string, question: string): string {
  const said = wordsOf(title);
  const asked = wordsOf(question);
  let best: string[] = [];
  for (let from = 0; from < said.length; from += 1) {
    for (let at = 0; at < asked.length; at += 1) {
      let length = 0;
      while (said[from + length] !== undefined && said[from + length] === asked[at + length]) {
        length += 1;
      }
      if (length > best.length) {
        best = said.slice(from, from + length);
      }
    }
  }
  const articles = ["a", "an", "the"];
  while (best.length > 0 && articles.includes(best[0] ?? "")) {
    best = best.slice(1);
  }
  if (best.length >= 2) {
    return `the ${best.join(" ")} change`;
  }
  return /^(A|An|The) /.test(title) ? title[0]?.toLowerCase() + title.slice(1) : title;
}

/** What a section that Board could not fill reads: its state and what fills it. */
export type Gap = { state: string; fills: string };

/** The words of each code that the projects plugin names for a section it cannot fill yet. */
const gaps: Record<string, Gap> = {
  "projects::changes::unlinked": {
    state: "not available yet",
    fills:
      "Board lists a project's changes once each change names its project. That arrives in projects plugin PR 3.",
  },
  "projects::evals::unlinked": {
    state: "not available yet",
    fills:
      "Board lists a project's evals once each eval names its project. That arrives in projects plugin PR 3.",
  },
  "projects::workspaces::unlinked": {
    state: "not available yet",
    fills:
      "Board links a workspace to a project from the workspace's mxv project field, in projects plugin PR 6.",
  },
  "flightdeck::projects::section_missing": {
    state: "not available",
    fills: "This Board's reply leaves the section out. A newer projects plugin sends it.",
  },
};

/**
 * Returns how a section that Board returned as `{unavailable: code}` reads:
 * a link that a later Board fills, or a failure on this poll, for the
 * section named `what`, such as `questions`.
 */
export function gapOf(code: string, what: string): Gap {
  const known = gaps[code];
  if (known !== undefined) {
    return known;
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

/** Returns whether a code names a section that a later Board fills, not a failure. */
export function isLater(code: string): boolean {
  return code in gaps;
}
