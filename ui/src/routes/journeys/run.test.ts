import { describe, expect, it } from "vitest";
import type { JourneyRun } from "@/api/journeys";
import { parseRecord } from "./model";
import {
  emptyWords,
  foldAt,
  folding,
  framesOf,
  summaryOf,
  type Titles,
  titleOf,
  titlesOf,
} from "./run";

/** A run of `steps`, each `[id, verdict]`, that started and finished eight seconds apart. */
function runOf(steps: [string, string][], bytes = 4500): JourneyRun {
  return {
    evidence: "/suites/journeys-reading/evidence/r1/open-todays-reading/steps",
    journey: "/journeys/reading/open-todays-reading.md",
    started: "2026-12-21T22:01:12Z",
    finished: "2026-12-21T22:01:20Z",
    folder: null,
    bytes,
    vars: {},
    steps: steps.map(([id, verdict]) => ({
      id,
      verdict,
      reason: null,
      cause: null,
      source: null,
      checks: [],
      commands: [],
      shots: [],
    })),
  };
}

describe("a journey run's words", () => {
  it("names each step by its title in the journey or in a shared steps record it uses", () => {
    const journey = parseRecord(`---
title: t
---

## Steps

use: /journeys/shelf/steps/find-a-book.md word=garden

### 3. Show the book
`);
    const shared = parseRecord(`## Steps

### 1. List the books on the shelf
`);

    const titles = titlesOf(
      journey.steps,
      new Map([["/journeys/shelf/steps/find-a-book.md", shared.steps]]),
    );

    expect(titles.get("show-the-book")).toBe("Show the book");
    expect(titles.get("list-the-books-on-the-shelf")).toBe("List the books on the shelf");
    expect(titles.get("before")).toBe("Before the steps");
  });

  it("names a shared step by its heading with the use line's values in place, as the run names it", () => {
    const journey = parseRecord(`## Steps

use: /journeys/shelf/steps/sign-in.md reader=ada

### 1. Show the book
`);
    const shared = parseRecord(`## Steps

### Sign in as {reader}
`);

    const titles = titlesOf(
      journey.steps,
      new Map([["/journeys/shelf/steps/sign-in.md", shared.steps]]),
    );

    expect(titles.get("sign-in-as-ada")).toBe("Sign in as ada");
  });

  it("fills a title's placeholder with the value the run kept", () => {
    const titles: Titles = new Map([["take-subject", "Take “{subject}”"]]);

    expect(titleOf(titles, "take-subject", { subject: "Re: your order" })).toBe(
      "Take “Re: your order”",
    );
  });

  it("keeps a title's placeholder when the run kept no value for it", () => {
    const titles: Titles = new Map([["take-subject", "Take “{subject}”"]]);

    expect(titleOf(titles, "take-subject", {})).toBe("Take “{subject}”");
    expect(titleOf(titles, "gone", {})).toBeNull();
  });

  it("sums a run up as its outcome, finish time, own steps, whole seconds and bytes kept", () => {
    const run = runOf([
      ["before", "pass"],
      ["open-the-page", "pass"],
      ["read-the-first-entry", "pass"],
    ]);

    expect(summaryOf(run, "pass")).toBe("passed · 21 Dec 22:01 UTC · 2 steps · 8 s · 4.5 KB kept");
    expect(framesOf(run).map((frame) => frame.number)).toEqual([1, 2]);
  });

  it("folds output past twenty lines and keeps shorter output whole", () => {
    const long = `${Array.from({ length: foldAt + 3 }, (_, n) => `line ${n + 1}`).join("\n")}\n`;

    expect(folding(long).rest).toBe(3);
    expect(folding(long).head.split("\n")).toHaveLength(foldAt);
    expect(folding("one\ntwo\n")).toEqual({ head: "one\ntwo", rest: 0 });
  });

  it("says why a frame has no picture, for each reason the server gives", () => {
    expect(emptyWords(null)).toBe("No screenshot: this step has no shot: line.");
    expect(emptyWords({ file: "today.png", from: null, why: "no-folder" })).toBe(
      "No screenshot on this Mac: Board keeps failed steps' screenshots only, and this run's folder is not here.",
    );
    expect(emptyWords({ file: "today.png", from: null, why: "not-in-folder" })).toBe(
      "No screenshot: today.png is not in the run folder.",
    );
    expect(emptyWords({ file: "today.png", from: null, why: "not-taken" })).toBe(
      "No screenshot: the run found no today.png when the step ran.",
    );
    expect(emptyWords({ file: "today.png", from: "this-mac", why: null })).toBeNull();
  });
});
