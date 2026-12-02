import { queryOptions } from "@tanstack/react-query";
import { z } from "@/api/zod";
import { getJson, postJson } from "./client";

// The documents of `flightdeck projects list --json --full` and
// `flightdeck projects show <name> --json`, which `GET /api/projects` and
// `GET /api/projects/<name>` send, and the reply of
// `POST /api/projects/actions`. No object is strict, so a field that Board
// adds later does not break the page.

const Count = z.number().int().nonnegative();

const Status = z.enum(["active", "paused", "done", "dropped"]);
export type Status = z.infer<typeof Status>;

/** One project as a row of the Projects page's realm cards. */
const ProjectRow = z.object({
  name: z.string(),
  path: z.string(),
  title: z.string(),
  status: Status,
  paused_reason: z.string().nullable(),
  board: z.string(),
  realm: z.string(),
  parent: z.string().nullable(),
  depth: Count,
  repositories: z.array(z.string()),
  open_tasks: Count,
  done_tasks: Count,
  questions: Count,
  changes: Count.nullable(),
  landing: Count.nullable(),
  last_activity: z.string().nullable(),
});
export type ProjectRow = z.infer<typeof ProjectRow>;

const ProjectsList = z.object({
  data: z.array(ProjectRow),
  summary: z.object({
    projects: Count,
    waiting: Count,
    questions: Count,
    landing: Count.nullable(),
    statuses: z.record(z.string(), Count),
    boards: z.array(z.string()),
    headline: z.string(),
  }),
});
export type ProjectsList = z.infer<typeof ProjectsList>;

/**
 * A section of `projects.show`: its items, or the code of why Board could
 * not fill it.
 */
function section<T extends z.ZodType>(item: T) {
  return z.union([z.array(item), z.object({ unavailable: z.string() })]);
}

export type Section<T> = T[] | { unavailable: string };

/** Returns the items of `section`, or null when Board could not fill it. */
export function itemsOf<T>(section: Section<T>): T[] | null {
  return Array.isArray(section) ? section : null;
}

/** Returns Board's code of an unavailable `section`, or null. */
export function codeOf<T>(section: Section<T>): string | null {
  return Array.isArray(section) ? null : section.unavailable;
}

const Named = z.object({ path: z.string(), name: z.string(), title: z.string().nullable() });

const Project = z.object({
  path: z.string(),
  name: z.string(),
  title: z.string(),
  status: Status,
  paused_reason: z.string().nullable(),
  parent: z.string().nullable(),
  board: z.string(),
  realm: z.string(),
  ancestors: z.array(Named),
  body: z.string().nullable(),
});
export type Project = z.infer<typeof Project>;

const Mount = z.object({
  path: z.string(),
  checkout: z.string().nullable(),
  follow: z.string().nullable(),
});

const Repository = z.object({
  path: z.string(),
  remote: z.string(),
  mounts: z.array(Mount),
  open_changes: Count.nullable(),
});
export type Repository = z.infer<typeof Repository>;

const Child = z.object({
  path: z.string(),
  name: z.string().nullable(),
  title: z.string(),
  status: Status,
  tasks_open: Count.nullable(),
  questions: Count.nullable(),
});
export type Child = z.infer<typeof Child>;

const Task = z.object({
  path: z.string(),
  title: z.string().nullable(),
  status: z.string().nullable(),
  parent: z.string().nullable(),
  depth: Count,
  missing: z.boolean(),
  claimed_by: z.string().nullable(),
  due: z.string().nullable(),
  summary: z.string().nullable(),
});
export type Task = z.infer<typeof Task>;

const Choice = z.object({ id: z.string(), text: z.string(), approves: z.string().nullable() });
export type Choice = z.infer<typeof Choice>;

const Question = z.object({
  path: z.string(),
  question: z.string(),
  asked: z.string(),
  blocks: z.string().nullable(),
  blocked_work: z.string().nullable(),
  session: z.string().nullable(),
  options: z.array(Choice),
  recommendation: z.string().nullable(),
  why: z.string().nullable(),
});
export type Question = z.infer<typeof Question>;

const Decision = z.object({
  path: z.string(),
  decision: z.string(),
  decided: z.string(),
  by: z.string().nullable(),
});
export type Decision = z.infer<typeof Decision>;

const Answered = z.object({
  path: z.string(),
  question: z.string(),
  option: z.string().nullable(),
  text: z.string().nullable(),
  answered: z.string(),
});
export type Answered = z.infer<typeof Answered>;

const Change = z.object({
  path: z.string(),
  title: z.string(),
  phase: z.string(),
  repository: z.string(),
  pull_request: z.number().int().nullable(),
  waits_on: z.string().nullable(),
  owner: z.boolean(),
  workspace: z.string().nullable(),
  touched: z.string().nullable(),
  task: z.string().nullable(),
});
export type Change = z.infer<typeof Change>;

const ChangeCounts = z.object({ open: Count, landing: Count });

const ProjectShow = z.object({
  data: z.object({
    project: Project,
    headline: z.string(),
    repos: section(Repository),
    children: section(Child),
    tasks: section(Task),
    questions: section(Question),
    decisions: section(Decision),
    answers: section(Answered),
    records: section(z.object({ path: z.string(), type: z.string() })),
    changes: section(Change),
    evals: section(z.unknown()),
    workspaces: section(z.unknown()),
    counts: z.object({
      tasks_open: Count,
      tasks_done: Count,
      questions: Count,
      decisions: Count,
      changes: ChangeCounts.nullable(),
    }),
    last_activity: z.string().nullable(),
  }),
});
export type ProjectShow = z.infer<typeof ProjectShow>["data"];

/**
 * How long the page waits for a projects reply: Board's call may take its
 * whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** The Projects list, asked again every 30 seconds while the tab is visible. */
export function projectsQuery() {
  return queryOptions({
    queryKey: ["projects"],
    queryFn: ({ signal }) => getJson("/api/projects", ProjectsList, signal, deadlineMs),
    refetchInterval: 30_000,
    staleTime: 0,
  });
}

/** Returns the address of the project `name` in the board at `board`. */
function showPath(name: string, board: string | null): string {
  const path = `/api/projects/${encodeURIComponent(name)}`;
  return board === null || board === "/"
    ? path
    : `${path}?${new URLSearchParams({ board }).toString()}`;
}

/** One project, asked again every 15 seconds while the tab is visible. */
export function projectQuery(name: string, board: string | null) {
  return queryOptions({
    queryKey: ["projects", board ?? "/", name],
    queryFn: async ({ signal }) =>
      (await getJson(showPath(name, board), ProjectShow, signal, deadlineMs)).data,
    refetchInterval: 15_000,
    staleTime: 0,
  });
}

/** One Board command that a button runs, as the server's action route takes it. */
export type Action =
  | {
      action: "answer";
      question: string;
      option: string;
      words: string | null;
      approves: string | null;
    }
  | { action: "remove_task"; project: string; task: string }
  | { action: "merge"; change: string }
  | { action: "claim"; task: string }
  | { action: "start_change"; mount: string; task: string; title: string }
  | { action: "mount"; repository: string }
  | { action: "next"; change: string }
  | { action: "open_checkout"; checkout: string };

const Step = z.object({
  argv: z.array(z.string()),
  ok: z.boolean(),
  code: z.string().nullable(),
  message: z.string().nullable(),
  output: z.unknown(),
});
export type Step = z.infer<typeof Step>;

const ActionReply = z.object({ steps: z.array(Step) });
export type ActionReply = z.infer<typeof ActionReply>;

/**
 * How long the page waits for a button: Board may ask for Touch ID or wait
 * on GitHub for up to 120 seconds.
 */
const actionDeadlineMs = 130_000;

/**
 * Runs `action`, with the `confirmation` id that a preview issued for Merge
 * and Remove from project ("" for none), and returns what each of its Board
 * commands did.
 */
export function runAction(
  action: Action,
  signal: AbortSignal,
  confirmation: string,
): Promise<ActionReply> {
  const body = { ...action, confirmation: confirmation || undefined };
  return postJson("/api/projects/actions", body, ActionReply, signal, actionDeadlineMs);
}

/** A preview's reply, of which the page reads only the id; the line it shows is its own. */
const Preview = z.object({ confirmation: z.string() });

/**
 * Returns the confirmation id that `action` needs before it runs. Merge and
 * Remove from project ask the server for a preview, which runs nothing and
 * binds the id to their command; every other action needs none, so its id
 * is "" and no request is sent.
 */
export async function confirmationOf(action: Action, signal: AbortSignal) {
  if (action.action !== "merge" && action.action !== "remove_task") {
    return "";
  }
  return (await postJson("/api/projects/previews", action, Preview, signal)).confirmation;
}
