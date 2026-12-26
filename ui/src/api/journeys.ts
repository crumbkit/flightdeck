import { z } from "@crumbkit/web/zod";
import { queryOptions } from "@tanstack/react-query";
import { getJson, getPicture } from "./client";

// The replies of `GET /api/journeys`, which carries the journeys plugin's
// `tree` output for each app as Board sent it, and of
// `GET /api/journeys/record`, one record's text. No object is strict, so a
// field that the plugin adds later does not break the page. A node's kind, a
// journey's surface and changes, and a result's outcome are read as any
// word, so a value that a later plugin adds is shown plainly instead of
// making the whole reply unreadable.

const Count = z.number().int().nonnegative();

/** `pass`, `fail`, `error` or `skipped` today. */
const Outcome = z.string();

/** The newest result for a journey across its app's runs. */
const Last = z.object({
  run: z.string(),
  outcome: Outcome,
  finished: z.string().nullable(),
  note: z.string().nullable(),
  evidence: z.string().nullable(),
});
export type Last = z.infer<typeof Last>;

const Journey = z.object({
  /** `cli`, `web` or `api` today. */
  surface: z.string(),
  /** `reads`, `writes` or `destroys` today. */
  changes: z.string(),
  last: Last.nullable(),
});

/** One node of an app's tree: an entry, a shared steps record, a shared step heading or a journey. */
export type Node = {
  /** `entry`, `steps`, `step` or `journey` today; the page draws any other kind as a plain branch. */
  kind: string;
  name: string;
  path: string | null;
  title: string | null;
  journeys: number;
  children: Node[];
  journey: z.infer<typeof Journey> | null;
};

const Node: z.ZodType<Node> = z.lazy(() =>
  z.object({
    kind: z.string(),
    name: z.string(),
    path: z.string().nullable(),
    title: z.string().nullable(),
    journeys: Count,
    children: z.array(Node),
    journey: Journey.nullable(),
  }),
);

const AppTree = z.object({
  app: z.string(),
  folder: z.string(),
  journeys: Count,
  tree: z.array(Node),
  /** The tool's commands that no journey starts at or covers, or null when flightdeck holds another tool or none. */
  gaps: z.array(z.string()).nullable(),
  problems: z.array(z.object({ path: z.string(), message: z.string() })),
});
export type AppTree = z.infer<typeof AppTree>;

export const JourneysReply = z.object({
  tool: z.string().nullable(),
  apps: z.array(AppTree),
});
export type JourneysReply = z.infer<typeof JourneysReply>;

const RecordReply = z.object({ path: z.string(), text: z.string() });

/** One board that the Journeys page may show. */
const Listed = z.object({
  /** The board's folder name, or `personal` for the personal board. */
  name: z.string(),
  /** The board's folder, with the home directory as `~`, or null. */
  folder: z.string().nullable(),
  /** Whether flightdeck started on this board. */
  start: z.boolean(),
});
export type Listed = z.infer<typeof Listed>;

const BoardsReply = z.object({
  boards: z.array(Listed),
  /** Why ~/.config/board/config.json could not be read, or null. */
  config: z.string().nullable(),
});
export type BoardsReply = z.infer<typeof BoardsReply>;

/**
 * Returns the address of the journeys route `route` with `values`, and the
 * board `board` when the page shows another board than the start board.
 */
function routeOf(route: string, board: string | null, values: Record<string, string> = {}): string {
  const query = new URLSearchParams(board === null ? values : { board, ...values }).toString();
  return query === "" ? route : `${route}?${query}`;
}

/**
 * How long the page waits for a journeys reply: the server's calls may take
 * their whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** The boards that the page may show, which change only when ~/.config/board/config.json does. */
export function journeyBoardsQuery() {
  return queryOptions({
    queryKey: ["journeys", "boards"],
    queryFn: ({ signal }) => getJson("/api/journeys/boards", BoardsReply, signal),
    staleTime: 60_000,
  });
}

/** Every app's tree on `board`, asked again every 30 seconds while the tab is visible. */
export function journeysQuery(board: string | null) {
  return queryOptions({
    queryKey: ["journeys", board],
    queryFn: ({ signal }) =>
      getJson(routeOf("/api/journeys", board), JourneysReply, signal, deadlineMs),
    refetchInterval: 30_000,
    staleTime: 0,
  });
}

/** One journey or steps record's text on `board`, which changes only when an agent edits it. */
export function journeyRecordQuery(board: string | null, path: string) {
  return queryOptions({
    queryKey: ["journeys", board, "record", path],
    queryFn: async ({ signal }) =>
      (
        await getJson(
          routeOf("/api/journeys/record", board, { path }),
          RecordReply,
          signal,
          deadlineMs,
        )
      ).text,
    staleTime: 60_000,
  });
}

/** One stream of a command: its text, or null when it was empty or the board lacks it. */
const Output = z.object({ text: z.string().nullable(), missing: z.boolean() });

/** One `shot:` screenshot: where its picture comes from, or why there is none. */
const Shot = z.object({
  file: z.string(),
  /** `board` or `this-mac` today, or null when there is no picture. */
  from: z.string().nullable(),
  /** `not-taken`, `no-folder` or `not-in-folder` today, or null with a picture. */
  why: z.string().nullable(),
});
export type Shot = z.infer<typeof Shot>;

const RunStep = z.object({
  id: z.string(),
  /** `pass`, `fail`, `blocked`, `skipped` or `unjudged` today. */
  verdict: z.string(),
  reason: z.string().nullable(),
  cause: z.string().nullable(),
  /** The shared steps record the step comes from, or null for the journey's own. */
  source: z.string().nullable(),
  checks: z.array(z.object({ line: z.string(), ok: z.boolean().nullable() })),
  commands: z.array(
    z.object({
      command: z.string(),
      status: z.number().int().nullable(),
      truncated: z.boolean(),
      stdout: Output,
      stderr: Output,
    }),
  ),
  shots: z.array(Shot),
});
export type RunStep = z.infer<typeof RunStep>;

const JourneyRun = z.object({
  evidence: z.string(),
  journey: z.string(),
  started: z.string().nullable(),
  finished: z.string().nullable(),
  /** The run folder on this Mac that passing steps' pictures come from, or null. */
  folder: z.string().nullable(),
  /** The bytes the board holds of the run: its command output and failed steps' screenshots. */
  committed: Count,
  /** The bytes of the run's folder on this Mac, or null when the folder is not here. */
  kept_here: Count.nullable(),
  /** The values the run kept, such as `subject`, which headings name as `{subject}`. */
  vars: z.record(z.string(), z.string()),
  steps: z.array(RunStep),
});
export type JourneyRun = z.infer<typeof JourneyRun>;

/** One run's steps, checks and output on `board`, which never change once recorded. */
export function journeyRunQuery(board: string | null, evidence: string) {
  return queryOptions({
    queryKey: ["journeys", board, "run", evidence],
    queryFn: ({ signal }) =>
      getJson(routeOf("/api/journeys/run", board, { evidence }), JourneyRun, signal, deadlineMs),
    staleTime: Number.POSITIVE_INFINITY,
  });
}

/** One screenshot of a run on `board`, as a `data:` address. */
export function journeyShotQuery(board: string | null, evidence: string, file: string) {
  return queryOptions({
    queryKey: ["journeys", board, "shot", evidence, file],
    queryFn: ({ signal }) =>
      getPicture(routeOf("/api/journeys/shot", board, { evidence, file }), signal, deadlineMs),
    staleTime: Number.POSITIVE_INFINITY,
    retry: false,
  });
}
