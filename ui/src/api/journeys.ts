import { queryOptions } from "@tanstack/react-query";
import { z } from "@/api/zod";
import { getJson } from "./client";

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

/**
 * How long the page waits for a journeys reply: the server's calls may take
 * their whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** Every app's tree, asked again every 30 seconds while the tab is visible. */
export function journeysQuery() {
  return queryOptions({
    queryKey: ["journeys"],
    queryFn: ({ signal }) => getJson("/api/journeys", JourneysReply, signal, deadlineMs),
    refetchInterval: 30_000,
    staleTime: 0,
  });
}

/** One journey or steps record's text, which changes only when an agent edits it. */
export function journeyRecordQuery(path: string) {
  return queryOptions({
    queryKey: ["journeys", "record", path],
    queryFn: async ({ signal }) =>
      (
        await getJson(
          `/api/journeys/record?${new URLSearchParams({ path }).toString()}`,
          RecordReply,
          signal,
          deadlineMs,
        )
      ).text,
    staleTime: 60_000,
  });
}
