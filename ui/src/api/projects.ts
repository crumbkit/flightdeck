import { z } from "@crumbkit/web/zod";
import { queryOptions } from "@tanstack/react-query";
import { getJson, postJson } from "./client";
import type { projectRowSchema } from "./generated/projects-list/projectRowSchema";
import { projectsListSchema } from "./generated/projects-list/projectsListSchema";
import { projectsShowSchema } from "./generated/projects-show/projectsShowSchema";
import type { questionSchema } from "./generated/projects-show/questionSchema";
import type { statusSchema } from "./generated/projects-show/statusSchema";
import type { taskSchema } from "./generated/projects-show/taskSchema";

// The documents of `flightdeck projects list --json --full` and
// `flightdeck projects show <name> --json`, which `GET /api/projects` and
// `GET /api/projects/<name>` send, and the reply of
// `POST /api/projects/actions`, whose schema flightdeck does not publish.

export type Status = z.infer<typeof statusSchema>;

/** One project as a row of the Projects page's realm cards. */
export type ProjectRow = z.infer<typeof projectRowSchema>;
export type Task = z.infer<typeof taskSchema>;
export type Question = z.infer<typeof questionSchema>;
export type ProjectShow = z.infer<typeof projectsShowSchema>["data"];

/**
 * A section of `projects.show`: its items, or the code of why Board could
 * not fill it.
 */
export type Section<T> = T[] | { unavailable: string };

/** Returns the items of `section`, or null when Board could not fill it. */
export function itemsOf<T>(section: Section<T>): T[] | null {
  return Array.isArray(section) ? section : null;
}

/** Returns Board's code of an unavailable `section`, or null. */
export function codeOf<T>(section: Section<T>): string | null {
  return Array.isArray(section) ? null : section.unavailable;
}

/**
 * How long the page waits for a projects reply: Board's call may take its
 * whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** The Projects list, asked again every 30 seconds while the tab is visible. */
export function projectsQuery() {
  return queryOptions({
    queryKey: ["projects"],
    queryFn: ({ signal }) => getJson("/api/projects", projectsListSchema, signal, deadlineMs),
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
      (await getJson(showPath(name, board), projectsShowSchema, signal, deadlineMs)).data,
    refetchInterval: 15_000,
    staleTime: 0,
  });
}

/** One Board command that a button runs, as the server's action route takes it. */
export type Action =
  | { action: "answer"; question: string; option: string; words: string | null }
  | { action: "remove_task"; project: string; task: string }
  | { action: "claim"; task: string };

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
 * How long the page waits for a button: the server gives Board's command up
 * to 120 seconds.
 */
const actionDeadlineMs = 130_000;

/**
 * Runs `action`, with the `confirmation` id that a preview issued for
 * Remove from project ("" for none), and returns what its Board command did.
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
 * Returns the confirmation id that `action` needs before it runs. Remove
 * from project asks the server for a preview, which runs nothing and binds
 * the id to its command; every other action needs none, so its id
 * is "" and no request is sent.
 */
export async function confirmationOf(action: Action, signal: AbortSignal) {
  if (action.action !== "remove_task") {
    return "";
  }
  return (await postJson("/api/projects/previews", action, Preview, signal)).confirmation;
}
