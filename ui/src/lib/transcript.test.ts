import { describe, expect, it } from "vitest";
import { drawnKey, type Run, transcript } from "./transcript";

const request = { path: ["books", "show"], values: { "<ID>": ["2"] } };

describe("transcript", () => {
  it("keeps the old runs when a new one starts", () => {
    let runs: Run[] = [];
    runs = transcript(runs, {
      type: "add",
      number: 1,
      request,
      line: { text: "shelf books show 2", copyable: true },
      long: false,
    });
    runs = transcript(runs, {
      type: "add",
      number: 2,
      request,
      line: { text: "shelf books show 2", copyable: true },
      long: false,
    });

    expect(runs.map((run) => [run.number, run.state.kind])).toEqual([
      [1, "starting"],
      [2, "starting"],
    ]);
  });

  it("follows a run from its start through its lines to its end, in one frame's batch of events", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request,
      line: { text: "page line", copyable: true },
      long: false,
    });
    const events = [
      {
        event: "started",
        run: "r1",
        line: "shelf books show 2",
        started_at: "2026-11-02T09:00:00Z",
      },
      { event: "line", text: '{"schema":"s","data":[]}' },
      { event: "ended", outcome: { kind: "result" }, exit: 0, duration_ms: 412 },
    ] as const;
    runs = transcript(runs, { type: "events", number: 1, events: [...events] });

    expect(runs[0]).toEqual({
      number: 1,
      request,
      line: "shelf books show 2",
      copyable: true,
      long: false,
      state: {
        kind: "ended",
        startedAt: "2026-11-02T09:00:00Z",
        lines: ['{"schema":"s","data":[]}'],
        exit: 0,
        durationMs: 412,
        outcome: { kind: "result" },
      },
    });
  });

  it("ignores the keepalive lines of a quiet run", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request,
      line: { text: "page line", copyable: true },
      long: false,
    });
    const started = {
      event: "started",
      run: "r1",
      line: "shelf books show 2",
      started_at: "2026-11-02T09:00:00Z",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [started] });
    const before = runs;
    runs = transcript(runs, { type: "events", number: 1, events: [{ event: "alive" }] });

    expect(runs).toEqual(before);
  });

  it("shows a stream that closes before its ended line as cut off, with the lines so far", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request,
      line: { text: "page line", copyable: true },
      long: false,
    });
    const started = {
      event: "started",
      run: "r1",
      line: "shelf books show 2",
      started_at: "2026-11-02T09:00:00Z",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [started] });
    runs = transcript(runs, { type: "events", number: 1, events: [{ event: "line", text: "{}" }] });
    runs = transcript(runs, { type: "closed", number: 1 });

    expect(runs[0]?.state).toEqual({
      kind: "cut",
      startedAt: "2026-11-02T09:00:00Z",
      lines: ["{}"],
      words: null,
    });
  });

  it("keeps an ended run as it is when its stream closes", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request,
      line: { text: "page line", copyable: true },
      long: false,
    });
    const ended = { event: "ended", outcome: { kind: "result" }, exit: 0, duration_ms: 1 } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [ended] });
    const before = runs;
    runs = transcript(runs, { type: "closed", number: 1 });

    expect(runs).toEqual(before);
  });

  it("keeps the lines of a stream that breaks after it started, as a cut-off run with the error", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request,
      line: { text: "page line", copyable: true },
      long: false,
    });
    const started = {
      event: "started",
      run: "r1",
      line: "shelf books show 2",
      started_at: "2026-11-02T09:00:00Z",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [started] });
    runs = transcript(runs, { type: "events", number: 1, events: [{ event: "line", text: "{}" }] });
    runs = transcript(runs, { type: "broken", number: 1, words: "The server did not answer." });

    expect(runs[0]?.state).toEqual({
      kind: "cut",
      startedAt: "2026-11-02T09:00:00Z",
      lines: ["{}"],
      words: "The server did not answer.",
    });
  });
});

describe("a run whose value holds a backtick", () => {
  it("keeps the page's line and offers no copy when the server sends no line", () => {
    let runs = transcript([], {
      type: "add",
      number: 1,
      request: { path: ["books", "show"], values: { "<ID>": ["a`b"] } },
      line: { text: "shelf books show a`b", copyable: false },
      long: false,
    });
    const started = {
      event: "started",
      run: "r1",
      line: null,
      started_at: "2026-11-02T09:00:00Z",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [started] });

    expect(runs[0]?.line).toBe("shelf books show a`b");
    expect(runs[0]?.copyable).toBe(false);
    expect(runs[0]?.state.kind).toBe("running");
  });
});

describe("a preview card", () => {
  const remove = { path: ["books", "remove"], values: { "<ID>": ["2"] } };
  const started = {
    event: "started",
    run: "r1",
    line: "shelf books remove 2",
    started_at: "2026-11-02T09:00:00Z",
    preview: true,
    confirmed_line: "shelf books remove --yes 2",
    confirmation: null,
  } as const;

  function previewed(): Run[] {
    return transcript([], {
      type: "preview",
      number: 1,
      request: remove,
      line: { text: "shelf books remove 2", copyable: true },
      long: false,
      basis: null,
      asks: true,
    });
  }

  it("holds the confirmation id that its dry run ended with", () => {
    let runs = previewed();
    runs = transcript(runs, { type: "events", number: 1, events: [started] });
    const ended = {
      event: "ended",
      outcome: { kind: "result" },
      exit: 0,
      duration_ms: 4,
      confirmation: "c1",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [ended] });

    expect(runs[0]?.ask).toEqual({
      basis: null,
      confirmation: "c1",
      confirmedLine: "shelf books remove --yes 2",
      answer: "open",
      asks: true,
    });
    expect(runs[0]?.state.kind).toBe("ended");
  });

  it("is complete at the started line of a command without a dry run", () => {
    let runs = previewed();
    const issued = { ...started, run: null, preview: false, confirmation: "c1" } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [issued] });
    runs = transcript(runs, { type: "closed", number: 1 });

    expect(runs[0]?.state).toEqual({ kind: "issued" });
    expect(runs[0]?.ask?.confirmation).toBe("c1");
  });

  it("starts again as a run when the person confirms it", () => {
    let runs = previewed();
    runs = transcript(runs, { type: "answer", number: 1, answer: "confirmed" });

    expect(runs[0]?.ask?.answer).toBe("confirmed");
    expect(runs[0]?.state).toEqual({ kind: "starting" });
  });

  it("keeps its rows when the person cancels it", () => {
    let runs = previewed();
    runs = transcript(runs, { type: "events", number: 1, events: [started] });
    const before = runs[0]?.state;
    runs = transcript(runs, { type: "answer", number: 1, answer: "declined" });

    expect(runs[0]?.ask?.answer).toBe("declined");
    expect(runs[0]?.state).toBe(before);
  });

  it("takes only the first answer", () => {
    let runs = previewed();
    runs = transcript(runs, { type: "answer", number: 1, answer: "declined" });
    runs = transcript(runs, { type: "answer", number: 1, answer: "confirmed" });

    expect(runs[0]?.ask?.answer).toBe("declined");
  });
});

describe("a run whose page line offers no copy", () => {
  it("offers a copy once the server sends the line that it ran", () => {
    const request = { path: ["books", "show"], values: { "<ID>": ["2"] } };
    const line = { text: "shelf books show 2\\u{200b}", copyable: false };
    let runs = transcript([], { type: "add", number: 1, request, line, long: false });

    expect(runs[0]?.copyable).toBe(false);

    const started = {
      event: "started",
      run: "r1",
      line: "shelf books show 2",
      started_at: "2026-11-02T09:00:00Z",
    } as const;
    runs = transcript(runs, { type: "events", number: 1, events: [started] });

    expect(runs[0]).toMatchObject({ line: "shelf books show 2", copyable: true });
  });
});

describe("drawnKey", () => {
  const run = (state: Run["state"]): Run => ({
    number: 1,
    request: { path: ["books", "list"], values: {} },
    line: "books list",
    copyable: true,
    long: false,
    state,
  });

  it("changes when a starting run is refused, though the refusal adds no lines", () => {
    const starting = drawnKey([run({ kind: "starting" })]);
    const refused = drawnKey([run({ kind: "refused", problem: null, words: "refused" })]);

    expect(refused).not.toBe(starting);
  });

  it("changes when a running run ends without lines", () => {
    const running = drawnKey([run({ kind: "running", id: null, startedAt: "", lines: [] })]);
    const ended = drawnKey([
      run({
        kind: "ended",
        startedAt: null,
        lines: [],
        exit: 0,
        durationMs: 1,
        outcome: { kind: "result" },
      }),
    ]);

    expect(ended).not.toBe(running);
  });
});
