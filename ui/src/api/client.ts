import { z } from "@crumbkit/web/zod";
import { forgetToken, readToken, writeToken } from "@/storage";

const RunStep = z.object({ kind: z.literal("run"), call: z.string(), all: z.string().optional() });
const TerminalStep = z.object({ kind: z.literal("terminal"), call: z.string() });
const RetryStep = z.object({ kind: z.literal("retry") });

/**
 * What a failure says to do next, tagged by kind: run a command of the
 * tool, have a person run one in a terminal, run another program's command,
 * run the same one again later, make a repair and then take a `run`,
 * `terminal` or `retry` step, follow a hint, or nothing, for a reason. A
 * `run` with `all` runs the call once with every value of the failure's
 * field that `all` names in place of the call's placeholder. An `after`
 * whose next step is of a kind the page does not know keeps its repair.
 */
const Recovery = z.discriminatedUnion("kind", [
  RunStep,
  TerminalStep,
  z.object({
    kind: z.literal("program"),
    program: z.string(),
    args: z.array(z.string()),
    run: z.string(),
  }),
  RetryStep,
  z.object({
    kind: z.literal("after"),
    repair: z.string(),
    // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
    then: z
      .discriminatedUnion("kind", [RunStep, TerminalStep, RetryStep])
      .optional()
      .catch(undefined),
  }),
  z.object({ kind: z.literal("hint"), text: z.string() }),
  z.object({ kind: z.literal("none"), reason: z.string() }),
]);
export type Recovery = z.infer<typeof Recovery>;

/**
 * A place in a source that a failure points at: the span's byte offset and
 * length, and, when the tool could read the span, its 1-based line and
 * column and the lines around it.
 */
const Label = z.object({
  offset: z.number().int().nonnegative(),
  length: z.number().int().nonnegative(),
  line: z.number().int().positive().optional(),
  column: z.number().int().positive().optional(),
  name: z.string().optional(),
  text: z.string().optional(),
  excerpt: z.object({ line: z.number().int().positive(), text: z.string() }).optional(),
});
export type Label = z.infer<typeof Label>;

/**
 * A failure document, with the fields the page reads: crumbkit's failure
 * document, which a tool prints and the runner answers with, or the
 * server's problem document of a refused request, which carries a `title`
 * in place of a `message`. Each has a stable `code`. A recovery, an
 * alternative or a label of a kind the page does not know is dropped, so
 * a newer tool's failure still draws. Each alternative is read on its own,
 * so one the page cannot read leaves the others in place.
 */
export const FailureDocument = z.object({
  code: z.string(),
  message: z.string().optional(),
  cause: z.string().optional(),
  recovery: Recovery.optional().catch(undefined),
  alternatives: z
    .array(z.unknown())
    .transform((steps) =>
      steps.flatMap((step) => {
        const parsed = Recovery.safeParse(step);
        return parsed.success ? [parsed.data] : [];
      }),
    )
    .optional()
    .catch(undefined),
  labels: z.array(Label).optional().catch(undefined),
  fields: z.record(z.string(), z.unknown()).optional(),
  title: z.string().optional(),
});
export type FailureDocument = z.infer<typeof FailureDocument>;

/** Why a request to the server failed, in terms a screen can word (APP-14). */
export type ApiFailure =
  | { kind: "status"; status: number; problem: FailureDocument | null }
  | { kind: "shape"; issues: string }
  | { kind: "network" }
  /** The connection broke while the page read an answer that had begun. */
  | { kind: "broken" };

export class ApiError extends Error {
  readonly failure: ApiFailure;

  constructor(failure: ApiFailure, options?: ErrorOptions) {
    super(`request failed: ${failure.kind}`, options);
    this.name = "ApiError";
    this.failure = failure;
  }
}

/** How long one request other than a run may take (BASE-26). */
const deadlineMs = 10_000;

// The token of this tab's session. The page keeps it in memory and in
// sessionStorage, so a reload keeps the session and a browser that refuses
// storage still signs in once.
let token: string | null = readToken();

/** Returns true when the page holds a token. */
export function hasToken(): boolean {
  return token !== null;
}

/** Keeps the token that the server gave in exchange for the launch code. */
export function keepToken(value: string): void {
  token = value;
  writeToken(value);
}

/** Forgets the token, after the server refused it. */
export function dropToken(): void {
  token = null;
  forgetToken();
}

function headers(json: boolean): Headers {
  const result = new Headers({ Accept: "application/json" });
  if (json) {
    result.set("Content-Type", "application/json");
  }
  if (token !== null) {
    result.set("Authorization", `Bearer ${token}`);
  }
  return result;
}

async function send(path: string, init: RequestInit): Promise<Response> {
  let response: Response;
  try {
    response = await fetch(path, init);
  } catch (error) {
    throw new ApiError({ kind: "network" }, { cause: error });
  }
  if (!response.ok) {
    throw new ApiError({
      kind: "status",
      status: response.status,
      problem: await problemOf(response),
    });
  }
  return response;
}

async function problemOf(response: Response): Promise<FailureDocument | null> {
  try {
    const parsed = FailureDocument.safeParse(await response.json());
    return parsed.success ? parsed.data : null;
  } catch {
    return null;
  }
}

async function parseJson<T>(response: Response, schema: z.ZodType<T>): Promise<T> {
  let body: unknown;
  try {
    body = await response.json();
  } catch (error) {
    throw new ApiError({ kind: "shape", issues: "the body is not JSON" }, { cause: error });
  }
  const parsed = schema.safeParse(body);
  if (!parsed.success) {
    throw new ApiError({ kind: "shape", issues: parsed.error.message }, { cause: parsed.error });
  }
  return parsed.data;
}

/**
 * The one place that calls `fetch` (BASE-7). Each function sends the token
 * when the page holds one, parses the answer with `schema`, so every value
 * past this module has the schema's type (BASE-21), and throws ApiError for
 * a refused or malformed answer, because TanStack Query takes a thrown
 * error as the query's failure (BASE-23). `getJson` gives up after
 * `deadline` milliseconds, 10 s unless the caller waits longer.
 */
export async function getJson<T>(
  path: string,
  schema: z.ZodType<T>,
  signal: AbortSignal,
  deadline = deadlineMs,
): Promise<T> {
  const response = await send(path, {
    signal: AbortSignal.any([signal, AbortSignal.timeout(deadline)]),
    headers: headers(false),
  });
  return parseJson(response, schema);
}

/**
 * Sends `body` as JSON and parses the answer with `schema`, giving up after
 * `deadline` milliseconds, 10 s unless the caller waits longer.
 */
export async function postJson<T>(
  path: string,
  body: unknown,
  schema: z.ZodType<T>,
  signal: AbortSignal,
  deadline = deadlineMs,
): Promise<T> {
  const response = await send(path, {
    method: "POST",
    signal: AbortSignal.any([signal, AbortSignal.timeout(deadline)]),
    headers: headers(true),
    body: JSON.stringify(body),
  });
  return parseJson(response, schema);
}

/**
 * Sends `body` as JSON and returns the answer's body as a stream, for a
 * route that answers with one JSON document per line.
 *
 * BASE-26's deadline is left out here: a run lasts as long as the tool runs,
 * and the caller's signal ends it. A deadline per run replaces this when
 * the page offers one.
 */
export async function postStream(
  path: string,
  body: unknown,
  signal: AbortSignal,
): Promise<ReadableStream<Uint8Array>> {
  const response = await send(path, {
    method: "POST",
    signal,
    headers: headers(true),
    body: JSON.stringify(body),
  });
  if (response.body === null) {
    throw new ApiError({ kind: "shape", issues: "the answer has no body" });
  }
  return response.body;
}

/**
 * Sends a POST without a body, for a route that answers 204 with none, such
 * as a run's cancel. TanStack Query gives a mutation no signal, so the
 * deadline alone ends the request.
 */
export async function postEmpty(path: string): Promise<void> {
  await send(path, {
    method: "POST",
    signal: AbortSignal.timeout(deadlineMs),
    headers: headers(true),
  });
}

/**
 * Gets a PNG picture and returns it as a `data:` address, which the page's
 * content security policy lets an image show; the picture route needs the
 * token, which an image's own request cannot send. Throws ApiError for a
 * refused answer or one that is not a PNG.
 */
export async function getPicture(
  path: string,
  signal: AbortSignal,
  deadline = deadlineMs,
): Promise<string> {
  const response = await send(path, {
    signal: AbortSignal.any([signal, AbortSignal.timeout(deadline)]),
    headers: headers(false),
  });
  if (response.headers.get("Content-Type") !== "image/png") {
    throw new ApiError({ kind: "shape", issues: "the answer is not a PNG picture" });
  }
  const bytes = new Uint8Array(await response.arrayBuffer());
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return `data:image/png;base64,${btoa(binary)}`;
}
