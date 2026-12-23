import { describe, expect, it } from "vitest";
import type { JourneyRun } from "@/api/journeys";
import { parseRecord } from "./model";
import {
  barOf,
  barWords,
  emptyWords,
  foldAt,
  folding,
  framesOf,
  goneWords,
  pngSize,
  positionsOf,
  runNumber,
  summaryOf,
  type Titles,
  titleOf,
  titlesOf,
} from "./run";

/** A run of `steps`, each `[id, verdict]`, that started and finished eight seconds apart. */
function runOf(
  steps: [string, string][],
  committed = 4500,
  keptHere: number | null = null,
): JourneyRun {
  return {
    evidence: "/suites/journeys-reading/evidence/r1/open-todays-reading/steps",
    journey: "/journeys/reading/open-todays-reading.md",
    started: "2026-12-21T22:01:12Z",
    finished: "2026-12-21T22:01:20Z",
    folder: keptHere === null ? null : "/runs/home/reading/open-todays-reading/1",
    committed,
    kept_here: keptHere,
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

  it("sums a run up as its outcome, finish time, own steps, whole seconds and bytes committed", () => {
    const run = runOf([
      ["before", "pass"],
      ["open-the-page", "pass"],
      ["read-the-first-entry", "pass"],
    ]);

    expect(summaryOf(run, "pass")).toBe(
      "passed · 21 Dec 22:01 UTC · 2 steps · 8 s · 4.5 KB committed",
    );
    expect(framesOf(run).map((frame) => frame.number)).toEqual([1, 2]);
  });

  it("says how much the run keeps on this Mac beside what it committed, when its folder is here", () => {
    const run = runOf([["open-the-page", "pass"]], 3100, 290_000);

    expect(summaryOf(run, "pass")).toBe(
      "passed · 21 Dec 22:01 UTC · 1 step · 8 s · 290.0 KB kept on this Mac, 3.1 KB committed",
    );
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

  it("says a step is no longer in the journey only once every record that names steps was read", () => {
    const step = runOf([["gone", "pass"]]).steps[0];
    if (step === undefined) {
      throw new Error("the run has a step");
    }

    expect(goneWords(step, "A title", { kind: "read" })).toBeNull();
    expect(goneWords(step, null, { kind: "reading" })).toBeNull();
    expect(goneWords(step, null, { kind: "read" })).toBe("This step is no longer in the journey.");
  });

  it("names the record that could not be read in place of saying the step is gone", () => {
    const taken = runOf([["sign-in-as-ada", "pass"]]).steps[0];
    if (taken === undefined) {
      throw new Error("the run has a step");
    }
    const step = { ...taken, source: "/journeys/shelf/steps/sign-in.md" };
    const failures = [
      { path: "/journeys/shelf/steps/other.md", words: "The server did not answer." },
      { path: "/journeys/shelf/steps/sign-in.md", words: "Board refused the read." },
    ];

    expect(goneWords(step, null, { kind: "unread", failures })).toBe(
      "This step's title is not shown: /journeys/shelf/steps/sign-in.md could not be read. Board refused the read.",
    );
    expect(goneWords({ ...step, source: null }, null, { kind: "unread", failures })).toBe(
      "This step's title is not shown: /journeys/shelf/steps/other.md could not be read. The server did not answer.",
    );
  });

  it("reads a screenshot's width and height from its PNG header, and nothing from other data", () => {
    // The first 24 bytes of a 1280 by 800 PNG: its signature and its IHDR's width and height.
    const head = "\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x05\x00\x00\x00\x03\x20";
    const png = `data:image/png;base64,${btoa(`${head}\x08\x06\x00\x00\x00rest`)}`;

    expect(pngSize(png)).toEqual({ width: 1280, height: 800 });
    expect(pngSize(`data:image/png;base64,${btoa("not a picture at all, just words")}`)).toBeNull();
    expect(pngSize("data:image/png;base64,")).toBeNull();
  });

  it("numbers each step by its position in the run, shared steps included, and leaves a repeated id unnumbered", () => {
    const run = runOf([
      ["before", "pass"],
      ["sign-in-as-ada", "pass"],
      ["see-the-letter", "fail"],
      ["look-again", "pass"],
      ["look-again", "pass"],
      ["after", "pass"],
    ]);
    const positions = positionsOf(run);

    expect(positions.get("sign-in-as-ada")).toBe(1);
    expect(positions.get("see-the-letter")).toBe(2);
    expect(positions.has("look-again")).toBe(false);
    expect(positions.has("before")).toBe(false);
    const shared = {
      kind: "step",
      number: "",
      title: "Sign in as {clerk}",
      id: "sign-in-as-clerk",
      command: null,
      action: null,
    } as const;
    expect(runNumber(positions, shared, { clerk: "ada" })).toBe(1);
    const own = { ...shared, number: "1", title: "See the letter", id: "see-the-letter" };
    expect(runNumber(positions, own, {})).toBe(2);
    expect(runNumber(positions, { ...own, id: "gone", title: "Gone" }, {})).toBeNull();
  });
});

describe("the Steps bar", () => {
  it("marks each step the run took, then each step it never reached as not run", () => {
    const run = runOf([
      ["before", "pass"],
      ["open-the-page", "pass"],
      ["mark-the-entry", "fail"],
    ]);
    const titles: Titles = new Map([["open-the-page", "Open the page"]]);

    const markers = barOf(run, titles, ["Go back to the list"]);

    expect(markers).toEqual([
      { number: 1, title: "Open the page", kind: "pass" },
      { number: 2, title: "mark-the-entry", kind: "fail" },
      { number: 3, title: "Go back to the list", kind: "un" },
    ]);
    expect(barWords(markers)).toBe("1 of 3 passed, failed at step 2, 1 not run");
  });

  it("counts a blocked step as not run and says how many of a passing run passed", () => {
    const blocked = barOf(
      runOf([
        ["a", "pass"],
        ["b", "blocked"],
      ]),
      new Map(),
      [],
    );
    expect(blocked.map((each) => each.kind)).toEqual(["pass", "un"]);
    expect(
      barWords(
        barOf(
          runOf([
            ["a", "pass"],
            ["b", "pass"],
          ]),
          new Map(),
          [],
        ),
      ),
    ).toBe("2 of 2 passed");
  });
});
