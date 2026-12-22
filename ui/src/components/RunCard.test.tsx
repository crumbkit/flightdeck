import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Command } from "@/api/model";
import type { RunRequest } from "@/api/runs";
import type { Run, RunState } from "@/lib/transcript";
import { command, shelf } from "../../tests/fixtures/shelf";
import { RunCard } from "./RunCard";

afterEach(() => {
  vi.restoreAllMocks();
});

const noop = () => undefined;
const startedAt = "2026-11-02T09:00:00Z";

/** Renders a card of `shown`, books show by default, in `state`, and returns what it composes. */
function renderCard(
  state: RunState,
  { line = "shelf books show 2 7 9", shown = command(shelf, "books show"), copyable = true } = {},
) {
  const composed: RunRequest[] = [];
  const run: Run = {
    number: 1,
    request: { path: shown.path, values: {} },
    line,
    copyable,
    long: false,
    state,
  };
  render(
    <RunCard
      run={run}
      tool={shelf}
      command={shown}
      link={null}
      cancelWords={null}
      onEdit={noop}
      onRunAgain={noop}
      onCancel={noop}
      onPageSize={noop}
      onCompose={(request) => composed.push(request)}
      onOpenLink={noop}
    />,
  );
  return composed;
}

function ended(lines: unknown[], exit = 0): RunState {
  return {
    kind: "ended",
    startedAt,
    lines: lines.map((line) => JSON.stringify(line)),
    exit,
    durationMs: 3,
    outcome: { kind: exit === 0 ? "result" : "result_with_failures" },
  };
}

const notFound = (key: string, index: number) => ({
  key,
  index,
  code: "shelf::books::not_found",
  message: `the catalogue has no book ${key}`,
  fields: { books: [Number(key)] },
  recovery: { kind: "run", call: "shelf books list" },
});

const list = command(shelf, "books list");

/** `books list` as if it streamed its rows, as `reading entries stream` does. */
const streaming: Command = { ...list, result: { ...list.result, form: "stream" } };

const item = (id: number) => JSON.stringify({ schema: "shelf/books-list/v1", data: { id } });

describe("RunCard", () => {
  it("offers Copy line for a line that each shell reads as its words", () => {
    renderCard({ kind: "starting" });

    expect(screen.getByRole("button", { name: "Copy line" })).toBeVisible();
  });

  it("shows the escaped line of a value with a hidden character and offers no Copy line", () => {
    renderCard({ kind: "starting" }, { line: "shelf books show Emma\\u{200b}", copyable: false });

    expect(screen.getByText("shelf books show Emma\\u{200b}")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Copy line" })).toBeNull();
  });

  it("copies a picked column that a row of data named as one word of --fields", async () => {
    const user = userEvent.setup();
    const unnamed: Command = { ...list, result: { ...list.result, columns: [] } };
    renderCard(
      ended([
        {
          schema: "shelf/books-list/v1",
          data: [
            { id: 2, "Jane's notes": "x" },
            { id: 7, "Jane's notes": "y" },
          ],
        },
      ]),
      {
        line: "shelf books list",
        shown: unnamed,
      },
    );

    await user.click(screen.getByText("Columns"));
    await user.click(screen.getByRole("checkbox", { name: "id" }));
    await user.click(screen.getByRole("button", { name: "Copy line" }));

    // biome-ignore lint/style/noRestrictedGlobals: the test reads what the page copied (BASE-7)
    expect(await navigator.clipboard.readText()).toBe(
      "shelf books list --fields 'Jane'\\''s notes'",
    );
  });

  it("offers no Copy line once a picked column holds a hidden character", async () => {
    const user = userEvent.setup();
    const unnamed: Command = { ...list, result: { ...list.result, columns: [] } };
    renderCard(
      ended([
        {
          schema: "shelf/books-list/v1",
          data: [
            { id: 2, "Emma\u200b": "x" },
            { id: 7, "Emma\u200b": "y" },
          ],
        },
      ]),
      {
        line: "shelf books list",
        shown: unnamed,
      },
    );

    await user.click(screen.getByText("Columns"));
    await user.click(screen.getByRole("checkbox", { name: "id" }));

    expect(screen.getByText("shelf books list --fields Emma\\u{200b}")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Copy line" })).toBeNull();
  });

  it("lists the same item failure twice without a duplicate key", () => {
    const errors = vi.spyOn(console, "error").mockImplementation(noop);
    const failure = notFound("7", 0);

    renderCard(ended([{ schema: "s", data: [], failures: [failure, failure] }], 1));

    expect(screen.getAllByRole("alert")).toHaveLength(2);
    expect(errors).not.toHaveBeenCalled();
  });

  it("shows no code for a refusal that came without a document", () => {
    renderCard({ kind: "refused", problem: null, words: "The server refused the request." });

    expect(screen.getByRole("alert").querySelector("code")).toBeNull();
  });

  it("draws a batch's failures in key order, each headed by its key and index", () => {
    renderCard(
      ended(
        [
          {
            schema: "shelf/books-show/v1",
            data: [{ id: 2, title: "Frankenstein" }],
            failures: [notFound("9", 2), notFound("7", 1)],
          },
        ],
        1,
      ),
    );

    const cards = screen.getAllByRole("alert");
    expect(cards.map((card) => card.querySelector("p")?.textContent)).toEqual([
      "7 (index 1)the catalogue has no book 7",
      "9 (index 2)the catalogue has no book 9",
    ]);
    expect(within(cards[0] ?? document.body).getByText("shelf::books::not_found")).toBeVisible();
  });

  it("fills the composer from a failure's recovery chip and runs nothing", async () => {
    const user = userEvent.setup();
    const composed = renderCard(
      ended([{ schema: "s", data: [], failures: [notFound("7", 0)] }], 1),
    );

    await user.click(screen.getByRole("button", { name: "books list" }));

    expect(composed).toEqual([{ path: ["books", "list"], values: {} }]);
  });

  it("underlines the refused word of the line and draws the tool's alternatives as quiet chips", () => {
    const failure = {
      code: "shelf::cli::usage",
      message: "--limit takes a whole number from 1 to 100",
      fields: { argument: "--limit", value: "101", most: 100 },
      recovery: { kind: "run", call: "shelf books list --all --json" },
      alternatives: [{ kind: "run", call: "shelf books list --limit 100 --json" }],
    } as const;
    const state: RunState = {
      kind: "ended",
      startedAt,
      lines: [JSON.stringify({ schema: "shelf/failure/v1", ...failure })],
      exit: 2,
      durationMs: 3,
      outcome: {
        kind: "tool_failure",
        failure: { ...failure, alternatives: [...failure.alternatives] },
      },
    };

    renderCard(state, { line: "shelf books list --limit=101", shown: list });

    expect(screen.getByText("--limit=101")).toHaveClass("decoration-wavy");
    expect(screen.getByRole("button", { name: "books list --all --json" })).toHaveClass(
      "bg-primary",
    );
    expect(screen.getByRole("button", { name: "books list --limit 100 --json" })).toHaveClass(
      "bg-muted",
    );
  });

  it("draws an after step as its repair and then its run step as the primary chip, which fills the composer", async () => {
    const user = userEvent.setup();
    const failure = {
      ...notFound("7", 0),
      recovery: {
        kind: "after",
        repair: "sync the clone",
        // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
        then: { kind: "run", call: "shelf books list" },
      },
    };
    const composed = renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(screen.getByText("Sync the clone, then")).toHaveClass("text-muted-foreground");
    await user.click(screen.getByRole("button", { name: "books list" }));

    expect(screen.getByRole("button", { name: "books list" })).toHaveClass("bg-primary");
    expect(composed).toEqual([{ path: ["books", "list"], values: {} }]);
  });

  it("draws an after step whose next step is a retry as one sentence", () => {
    const failure = {
      ...notFound("7", 0),
      recovery: {
        kind: "after",
        repair: "wait for the other write to finish",
        // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
        then: { kind: "retry" },
      },
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(
      screen.getByText("Wait for the other write to finish, then run the same command again."),
    ).toBeVisible();
  });

  it("draws an after step whose next step is a terminal step as one sentence that names the command, with no chip", () => {
    const failure = {
      ...notFound("7", 0),
      recovery: {
        kind: "after",
        repair: "sync the clone",
        // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
        then: { kind: "terminal", call: "shelf books list" },
      },
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(screen.getByText("shelf books list").closest("span")).toHaveTextContent(
      "Sync the clone, then run shelf books list in a terminal.",
    );
    expect(screen.queryByRole("button", { name: "books list" })).toBeNull();
  });

  it("draws an after step whose next step is of a kind it does not know as its repair alone", () => {
    const failure = {
      ...notFound("7", 0),
      recovery: {
        kind: "after",
        repair: "wait for the sync",
        // biome-ignore lint/suspicious/noThenProperty: crumbkit's failure document names this field then
        then: { kind: "teleport" },
      },
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(screen.getByText("Wait for the sync.")).toHaveClass("text-muted-foreground");
  });

  it("draws a terminal step as words that name the command, with no chip", () => {
    const failure = {
      ...notFound("7", 0),
      recovery: { kind: "terminal", call: "shelf books list" },
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    const words = screen.getByText("shelf books list").closest("span");
    expect(words).toHaveTextContent("Run shelf books list in a terminal.");
    expect(screen.queryByRole("button", { name: "books list" })).toBeNull();
  });

  it("draws a program step as words that name its command line, with no chip", () => {
    const failure = {
      ...notFound("7", 0),
      alternatives: [
        { kind: "program", program: "rm", args: ["removed.txt"], run: "rm removed.txt" },
      ],
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(screen.getByText("rm removed.txt").closest("span")).toHaveTextContent(
      "Run rm removed.txt.",
    );
    expect(screen.getByRole("button", { name: "books list" })).toHaveClass("bg-primary");
  });

  it("leaves out a recovery of a kind it does not know and keeps the chip of its run alternative", () => {
    const failure = {
      ...notFound("7", 0),
      recovery: { kind: "teleport" },
      alternatives: [{ kind: "teleport" }, { kind: "run", call: "shelf books list" }],
    };
    renderCard(ended([{ schema: "s", data: [], failures: [failure] }], 1));

    expect(screen.getByRole("button", { name: "books list" })).toHaveClass("bg-muted");
  });

  it("shows a listing's next step as a chip after its footer", () => {
    const step = {
      text: "takes up to 100 ids in one call.",
      commands: [{ call: "shelf books show <ID>..." }],
    };
    const page = { schema: "s", data: [{ id: 1 }, { id: 2 }], total: 6, truncated: true };

    renderCard(ended([{ ...page, next: [step] }]), { line: "shelf books list", shown: list });

    expect(screen.getByRole("button", { name: "books show <ID>…" })).toBeVisible();
  });

  it("shows no next chip for a result without next steps", () => {
    const page = { schema: "s", data: [{ id: 1 }, { id: 2 }], total: 6, truncated: true };

    renderCard(ended([page]), { line: "shelf books list", shown: list });

    expect(screen.queryByText("Next:")).toBeNull();
  });

  it("shows three next chips and puts the rest behind +N more", async () => {
    const user = userEvent.setup();
    const calls = ["books show 1", "books show 2", "books show 3", "books show 4", "books show 5"];
    const steps = calls.map((call) => ({ text: "", commands: [{ call: `shelf ${call}` }] }));
    renderCard(ended([{ schema: "s", data: [{ id: 1 }, { id: 2 }], next: steps }]));

    expect(screen.queryByRole("button", { name: "books show 4" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "+2 more" }));

    expect(screen.getByRole("button", { name: "books show 5" })).toBeVisible();
  });

  it("draws a stream's rows as they arrive, with Cancel and a count of its rows", () => {
    renderCard(
      { kind: "running", id: "r1", startedAt, lines: [item(1), item(2)] },
      { line: "shelf books list", shown: streaming },
    );

    expect(screen.getAllByRole("row")).toHaveLength(3);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
    expect(
      screen.getByRole("region", { name: "Run 1: shelf books list, running · 2 rows" }),
    ).toBeVisible();
  });

  it("records the directory that the run used", () => {
    const run: Run = {
      number: 1,
      request: { path: ["books", "show"], values: {}, directory: "/home/you/books" },
      line: "shelf books show",
      copyable: true,
      long: false,
      state: { kind: "starting" },
    };
    render(
      <RunCard
        run={run}
        tool={shelf}
        command={command(shelf, "books show")}
        link={null}
        cancelWords={null}
        onEdit={noop}
        onRunAgain={noop}
        onCancel={noop}
        onPageSize={noop}
        onCompose={noop}
        onOpenLink={noop}
      />,
    );

    expect(screen.getByText("in /home/you/books")).toBeVisible();
  });

  it("keeps a cancelled run's rows and says how many it kept", () => {
    renderCard(
      {
        kind: "ended",
        startedAt,
        lines: [item(1), item(2)],
        exit: 130,
        durationMs: 900,
        outcome: { kind: "cancelled" },
      },
      { line: "shelf books list", shown: streaming },
    );

    expect(
      screen.getByText("cancelled · exit 130 · 2 rows kept", { selector: "span.font-mono" }),
    ).toBeVisible();
    expect(screen.getAllByRole("row")).toHaveLength(3);
    expect(screen.getByText(/cancelled, so its result is partial/)).toBeVisible();
  });

  it("keeps the rows of a stream whose connection broke, and says the connection broke", () => {
    renderCard(
      {
        kind: "cut",
        startedAt,
        lines: [item(1)],
        words: "The connection to flightdeck broke before the run ended.",
      },
      { line: "shelf books list", shown: streaming },
    );

    expect(screen.getAllByRole("row")).toHaveLength(2);
    expect(screen.getByRole("alert")).toHaveTextContent(/connection to flightdeck broke/);
  });

  it("says a finished run's status with its rows in its live region", () => {
    const page = {
      schema: "s",
      data: [{ id: 1 }, { id: 2 }, { id: 3 }],
      total: 3,
      truncated: false,
    };

    renderCard(ended([page]), { line: "shelf books list", shown: list });

    expect(screen.getByRole("status")).toHaveTextContent("exit 0 · 3 rows");
  });
});
