import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, FailureDocument, postStream } from "./client";
import { describeFailure, notStartedWord } from "./failure";

afterEach(() => {
  vi.unstubAllGlobals();
});

/** The failures that the run routes answer with, each with its status. */
const failures = [
  { status: 422, code: "flightdeck::run::refused", word: "refused" },
  { status: 422, code: "flightdeck::run::needs_confirmation", word: "refused" },
  { status: 422, code: "flightdeck::run::read_only", word: "refused" },
  { status: 422, code: "flightdeck::run::confirmation", word: "refused" },
  { status: 503, code: "flightdeck::run::busy", word: "busy" },
  { status: 503, code: "flightdeck::run::closed", word: "not started" },
  { status: 500, code: "flightdeck::run::spawn", word: "not started" },
  { status: 500, code: "flightdeck::run::random", word: "not started" },
  { status: 404, code: "flightdeck::run::not_running", word: "not started" },
];

describe("postStream", () => {
  it.each(failures)("reads the failure document of a $status reply with $code", async (failure) => {
    const document = {
      schema: "flightdeck/failure/v1",
      code: failure.code,
      cause: `the cause of ${failure.code}`,
      hint: "a hint",
      fields: { path: ["books", "show"] },
    };
    vi.stubGlobal("fetch", async () =>
      Response.json(document, {
        status: failure.status,
        headers: { "Content-Type": "application/problem+json" },
      }),
    );

    const error: unknown = await postStream("/api/runs", {}, new AbortController().signal).catch(
      (caught: unknown) => caught,
    );

    expect(error).toBeInstanceOf(ApiError);
    const problem =
      error instanceof ApiError && error.failure.kind === "status" ? error.failure.problem : null;
    expect(problem?.code).toBe(failure.code);
    expect(describeFailure(error)).toBe(`the cause of ${failure.code}`);
    expect(notStartedWord(problem)).toBe(failure.word);
  });
});

describe("FailureDocument", () => {
  it("reads after, terminal and program steps", () => {
    // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
    const after = { kind: "after", repair: "sync the clone", then: { kind: "retry" } };
    const terminal = { kind: "terminal", call: "board upgrade apply" };
    const program = { kind: "program", program: "git", args: ["status"], run: "git status" };

    const failure = FailureDocument.parse({
      code: "board::uri::not_found",
      recovery: after,
      alternatives: [terminal, program],
    });

    expect(failure.recovery).toEqual(after);
    expect(failure.alternatives).toEqual([terminal, program]);
  });

  it("drops a step of a kind it does not know and keeps the steps beside it", () => {
    const run = { kind: "run", call: "board ls /tasks" };

    const failure = FailureDocument.parse({
      code: "board::path::unknown",
      recovery: { kind: "teleport" },
      alternatives: [run, { kind: "teleport" }],
    });

    expect(failure.recovery).toBeUndefined();
    expect(failure.alternatives).toEqual([run]);
  });

  it("keeps the repair of an after step whose next step it does not know", () => {
    const failure = FailureDocument.parse({
      code: "board::store::busy",
      // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
      recovery: { kind: "after", repair: "wait", then: { kind: "teleport" } },
    });

    expect(failure.recovery).toEqual({ kind: "after", repair: "wait" });
  });
});
