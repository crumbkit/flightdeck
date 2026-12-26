import { z } from "@crumbkit/web/zod";
import { readLines } from "@/lib/ndjson";
import { ApiError, FailureDocument, postEmpty, postStream } from "./client";
import type { CommandPath } from "./model";

/**
 * The value of one argument as the page sends it: `true` for a flag that is
 * on, a string for a single value and a list of strings for a repeated one.
 */
export type Value = true | string | string[];

/**
 * A run request: the command's path and a value for each argument the
 * person set, by the argument's name in the model, such as `--limit` or
 * `<ID>`. The page never sends a command line as text. `directory` is the
 * absolute directory that the run starts in, or absent for the directory
 * flightdeck started in.
 */
export type RunRequest = {
  path: CommandPath;
  values: Record<string, Value>;
  directory?: string;
};

const Outcome = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("result") }),
  z.object({ kind: z.literal("result_with_failures") }),
  z.object({ kind: z.literal("tool_failure"), failure: FailureDocument }),
  z.object({ kind: z.literal("cancelled") }),
  z.object({ kind: z.literal("failed"), failure: FailureDocument }),
]);
export type Outcome = z.infer<typeof Outcome>;

/**
 * One line of a run's stream. A preview's `started` line adds `preview`,
 * false when the command has no dry run and the preview runs nothing, and
 * its `started` and `ended` lines add the confirmation id once it is issued.
 */
export const RunEvent = z.discriminatedUnion("event", [
  z.object({
    event: z.literal("started"),
    run: z.string().nullable(),
    /** The line the server runs, or null when a word cannot be one word of a printed command. */
    line: z.string().nullable(),
    started_at: z.string(),
    preview: z.boolean().optional(),
    /** The line as the confirmation runs it, which only a preview's line carries, or null as for `line`. */
    confirmed_line: z.string().nullable().optional(),
    confirmation: z.string().nullable().optional(),
  }),
  z.object({ event: z.literal("line"), text: z.string() }),
  // The server writes this during a quiet stretch of a run, and the page ignores it.
  z.object({ event: z.literal("alive") }),
  z.object({
    event: z.literal("ended"),
    outcome: Outcome,
    exit: z.number().int().nullable(),
    duration_ms: z.number().nonnegative(),
    confirmation: z.string().nullable().optional(),
  }),
]);
export type RunEvent = z.infer<typeof RunEvent>;

/** Parses one line of a run's stream, or throws ApiError for a line the page cannot read. */
export function parseEvent(line: string): RunEvent {
  let value: unknown;
  try {
    value = JSON.parse(line);
  } catch (error) {
    throw new ApiError(
      { kind: "shape", issues: "a line of the run is not JSON" },
      { cause: error },
    );
  }
  const parsed = RunEvent.safeParse(value);
  if (!parsed.success) {
    throw new ApiError({ kind: "shape", issues: parsed.error.message }, { cause: parsed.error });
  }
  return parsed.data;
}

/** What one run needs: the request, and where each event of its stream goes. */
export type RunCall = {
  request: RunRequest;
  onEvent: (event: RunEvent) => void;
  signal: AbortSignal;
};

/**
 * Sends the request to `route` and passes each event of its stream to
 * `onEvent` as it arrives. It resolves when the stream closes, whether or
 * not an `ended` line came, and throws ApiError when the server refuses the
 * request or the stream breaks. A connection that breaks after the stream
 * began is a `broken` failure, and an abort through `signal` is thrown as
 * it came.
 */
async function stream(route: string, { request, onEvent, signal }: RunCall): Promise<void> {
  const body = await postStream(route, request, signal);
  try {
    for await (const line of readLines(body)) {
      onEvent(parseEvent(line));
    }
  } catch (error) {
    if (error instanceof ApiError || signal.aborted) {
      throw error;
    }
    throw new ApiError({ kind: "broken" }, { cause: error });
  }
}

/** Starts a run at `POST /api/runs`, as `stream` does. */
export function streamRun(call: RunCall): Promise<void> {
  return stream("/api/runs", call);
}

/** Previews a command at `POST /api/previews`, as `stream` does. */
export function streamPreview(call: RunCall): Promise<void> {
  return stream("/api/previews", call);
}

/**
 * Runs a previewed command at `POST /api/confirmations/<id>`, as `stream`
 * does. The server runs it only when `id` was issued for the same request.
 */
export function streamConfirmation(id: string, call: RunCall): Promise<void> {
  return stream(`/api/confirmations/${encodeURIComponent(id)}`, call);
}

/**
 * Asks the server to cancel the run with the id that its `started` line
 * gave. The server stops the run's process, and the run's stream then ends
 * with the `cancelled` outcome.
 */
export async function cancelRun(id: string): Promise<void> {
  await postEmpty(`/api/runs/${encodeURIComponent(id)}/cancel`);
}
