import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JourneyRun } from "@/api/journeys";
import { playPace, Transcript } from "./Transcript";

const titles = new Map([
  ["list-the-books-on-the-shelf", "List the books on the shelf"],
  ["show-the-book", "Show the book"],
  ["show-a-book-that-does-not-exist", "Show a book that does not exist"],
]);

const long = `${Array.from({ length: 23 }, (_, n) => `Chapter ${n + 1}`).join("\n")}\n`;

/** A command-line run of three steps; the second prints 23 lines and the third failed. */
function runOf(): JourneyRun {
  const output = (text: string | null, missing = false) => ({ text, missing });
  return {
    evidence: "/suites/journeys-shelf/evidence/r1/a-missing-book-is-named/steps",
    journey: "/journeys/shelf/a-missing-book-is-named.md",
    started: null,
    finished: null,
    folder: null,
    committed: 0,
    kept_here: null,
    vars: {},
    steps: [
      {
        id: "list-the-books-on-the-shelf",
        verdict: "pass",
        reason: null,
        cause: null,
        source: null,
        checks: [],
        commands: [
          {
            command: "shelf books list --json",
            status: 0,
            truncated: false,
            stdout: output(null, true),
            stderr: output(null),
          },
        ],
        shots: [],
      },
      {
        id: "show-the-book",
        verdict: "pass",
        reason: null,
        cause: null,
        source: null,
        checks: [],
        commands: [
          {
            command: "shelf books show 41",
            status: 0,
            truncated: false,
            stdout: output(long),
            stderr: output(null),
          },
        ],
        shots: [],
      },
      {
        id: "show-a-book-that-does-not-exist",
        verdict: "fail",
        reason: null,
        cause: "product",
        source: null,
        checks: [],
        commands: [
          {
            command: "shelf books show 999999",
            status: 1,
            truncated: false,
            stdout: output(null),
            stderr: output("error: no such book\n"),
          },
        ],
        shots: [],
      },
    ],
  };
}

/** Answers whether the reader asked for reduced motion with `reduced`. */
function motion(reduced: boolean) {
  vi.stubGlobal("matchMedia", () => ({
    matches: reduced,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("a command-line run's transcript", () => {
  it("names each step by its title and shows each command's exit status and output", () => {
    motion(false);
    render(<Transcript run={runOf()} titles={titles} reading={{ kind: "read" }} playing={false} />);

    const steps = within(screen.getByRole("list", { name: "Transcript" })).getAllByRole("listitem");
    expect(steps).toHaveLength(3);
    expect(steps[2]).toHaveTextContent("3. Show a book that does not exist");
    expect(steps[2]).toHaveTextContent("exit 1");
    expect(steps[2]).toHaveTextContent("error: no such book");
    expect(steps[0]).toHaveTextContent("Output not in the board.");
  });

  it("folds output past twenty lines until the reader opens it", async () => {
    motion(false);
    render(<Transcript run={runOf()} titles={titles} reading={{ kind: "read" }} playing={false} />);

    expect(screen.queryByText(/Chapter 23/)).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Show 3 more lines" }));

    expect(screen.getByText(/Chapter 23/)).toBeVisible();
  });

  it("plays the steps one at a time at a fixed pace", () => {
    motion(false);
    vi.useFakeTimers();
    render(<Transcript run={runOf()} titles={titles} reading={{ kind: "read" }} playing />);

    const list = screen.getByRole("list", { name: "Transcript" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(1);
    act(() => {
      vi.advanceTimersByTime(playPace);
    });
    expect(within(list).getAllByRole("listitem")).toHaveLength(2);
    act(() => {
      vi.advanceTimersByTime(playPace * 5);
    });
    expect(within(list).getAllByRole("listitem")).toHaveLength(3);
  });

  it("shows every step at once when the reader asked for reduced motion", () => {
    motion(true);
    render(<Transcript run={runOf()} titles={titles} reading={{ kind: "read" }} playing />);

    expect(
      within(screen.getByRole("list", { name: "Transcript" })).getAllByRole("listitem"),
    ).toHaveLength(3);
  });
});
