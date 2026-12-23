import { describe, expect, it } from "vitest";
import { JourneysReply, type Last, type Node } from "@/api/journeys";
import reply from "../../../tests/fixtures/journeys.json";
import {
  findJourney,
  folded,
  journeysIn,
  matchIn,
  narrowed,
  parseRecord,
  rowsOf,
  statusOf,
  tally,
} from "./model";

/** Returns `value`, which the test knows is there. */
function there<T>(value: T | undefined): T {
  if (value === undefined) {
    throw new Error("the fixture lacks a node the test reads");
  }
  return value;
}

const shelf = there(JourneysReply.parse(reply).apps[1]);

const last = (outcome: Last["outcome"], note: string | null = null): Last => ({
  run: "/suites/journeys-shelf/runs/r1",
  outcome,
  finished: "2026-12-22T03:04:10Z",
  note,
  evidence: null,
});

describe("statusOf", () => {
  it("reads a failure's fault, failed step and message from the note the runner writes", () => {
    expect(
      statusOf(last("fail", "product defect at step show-the-book: the id was not named")),
    ).toEqual({
      kind: "failed",
      fault: "product",
      step: "show-the-book",
      message: "the id was not named",
    });
  });

  it("reads a skipped result whose note starts blocked as blocked", () => {
    expect(statusOf(last("skipped", "blocked: at step open: no browser on the runner"))).toEqual({
      kind: "blocked",
      fault: null,
      step: "open",
      message: "no browser on the runner",
    });
  });

  it("keeps a note in another shape whole and names no fault", () => {
    expect(statusOf(last("error", "the runner crashed"))).toEqual({
      kind: "failed",
      fault: null,
      step: null,
      message: "the runner crashed",
    });
    expect(statusOf(last("skipped")).kind).toBe("skipped");
  });

  it("calls an outcome that a later plugin adds an unknown result and keeps its note", () => {
    expect(statusOf(last("flaky", "passed on the second try"))).toEqual({
      kind: "unknown",
      fault: null,
      step: null,
      message: "passed on the second try",
    });
  });

  it("calls a journey with no result never run", () => {
    expect(statusOf(null)).toEqual({ kind: "never", fault: null, step: null, message: null });
  });
});

describe("the tree", () => {
  it("counts the journeys at or below a node that passed and failed", () => {
    expect(tally(there(shelf.tree[0]))).toEqual({ journeys: 4, passed: 1, failed: 1 });
    expect(tally(there(shelf.tree[1]))).toEqual({ journeys: 1, passed: 0, failed: 1 });
  });

  it("folds a branch whose only child is another branch into one row", () => {
    const chain: Node = {
      kind: "step",
      name: "a",
      path: null,
      title: "A",
      journeys: 2,
      journey: null,
      children: [{ ...there(shelf.tree[0]?.children[0]?.children[0]), name: "b", title: "B" }],
    };
    const row = folded(chain);
    expect(row.labels.map((node) => node.title)).toEqual(["A", "B"]);
    expect(row.children.map((node) => node.name)).toEqual([
      "a-missing-book-is-named",
      "read-a-books-details",
    ]);
  });

  it("puts each entry and each command with no journey in one list by name", () => {
    expect(
      rowsOf(shelf).map((row) => (row.kind === "gap" ? `gap ${row.name}` : row.node.name)),
    ).toEqual(["shelf books list", "shelf books remove", "gap shelf books summarize"]);
  });

  it("finds a journey by its path with its app", () => {
    const found = findJourney([shelf], "/journeys/shelf/an-empty-shelf-says-so.md");
    expect(found?.app.app).toBe("shelf");
    expect(found?.entry).toBe("shelf books list");
    expect(found?.node.title).toBe("A reader with an empty shelf is told that it holds no book");
    expect(findJourney([shelf], "/journeys/shelf/gone.md")).toBeNull();
  });
});

describe("parseRecord", () => {
  const text = `---
$type: journeys/journey/v1
title: A reader finds a book
actor: reader at a terminal
surface: cli
entry: shelf books list
changes: reads
covers:
  commands: [shelf books list]
---

Story.

## Before

- Add a book.

## Steps

use: /journeys/shelf/steps/find-a-book.md word=garden

### 3. Show the book

\`\`\`console
$ shelf books show {book}
? 0
\`\`\`

- expect: The details name the book.

### 4. Open the page

Open \`{url:web}\` and press "Books".

- see: heading "Books"

## After

- Nothing.
`;

  it("reads the frontmatter's top-level words and each step with its first command or action", () => {
    const record = parseRecord(text);
    expect(record.fields).toMatchObject({
      title: "A reader finds a book",
      actor: "reader at a terminal",
      changes: "reads",
      entry: "shelf books list",
    });
    expect(record.steps).toEqual([
      { kind: "use", path: "/journeys/shelf/steps/find-a-book.md", params: "word=garden" },
      {
        kind: "step",
        number: "3",
        title: "Show the book",
        id: "show-the-book",
        command: "shelf books show {book}",
        action: null,
      },
      {
        kind: "step",
        number: "4",
        title: "Open the page",
        id: "open-the-page",
        command: null,
        action: 'Open `{url:web}` and press "Books".',
      },
    ]);
  });

  it("reads a use line written as a list item inside a step", () => {
    const record = parseRecord("## Steps\n\n### 1. Sign in\n\n- use: /journeys/shelf/steps/a.md\n");
    expect(record.steps).toEqual([
      { kind: "step", number: "1", title: "Sign in", id: "sign-in", command: null, action: null },
      { kind: "use", path: "/journeys/shelf/steps/a.md", params: "" },
    ]);
  });
});

describe("narrowed", () => {
  const apps = JourneysReply.parse(reply).apps;
  const names = (kept: typeof apps) =>
    kept.flatMap((app) =>
      app.tree.flatMap((entry) => {
        const walk = (node: Node): string[] =>
          node.kind === "journey" ? [node.name] : node.children.flatMap(walk);
        return walk(entry);
      }),
    );

  it("keeps the journeys whose title, file name or entry holds the words, ignoring case", () => {
    expect(names(narrowed(apps, { q: "DETAILS", only: false }))).toEqual(["read-a-books-details"]);
    expect(names(narrowed(apps, { q: "empty-shelf-says-so.md", only: false }))).toEqual([
      "an-empty-shelf-says-so",
    ]);
    expect(names(narrowed(apps, { q: "books remove", only: false }))).toEqual([
      "remove-a-book-and-see-it-gone",
    ]);
    expect(narrowed(apps, { q: "refund", only: false })).toEqual([]);
  });

  it("with only, leaves out the journeys whose last run passed, and both must match", () => {
    const kept = names(narrowed(apps, { q: "", only: true }));
    expect(kept).not.toContain("open-todays-reading");
    expect(kept).not.toContain("read-a-books-details");
    expect(kept).toContain("an-empty-shelf-says-so");
    expect(kept).toContain("page-through-a-long-shelf");
    expect(names(narrowed(apps, { q: "reads its details", only: true }))).toEqual([]);
  });

  it("counts the journeys and lists no gaps while it narrows", () => {
    expect(journeysIn(apps)).toBe(7);
    const kept = narrowed(apps, { q: "shelf", only: false });
    expect(kept.every((app) => app.gaps === null || app.gaps.length === 0)).toBe(true);
    expect(narrowed(apps, { q: " ", only: false })).toBe(apps);
  });

  it("splits a title around the first place the words match", () => {
    expect(matchIn("Read a ticket and Reply", "reply")).toEqual([
      "Read a ticket and ",
      "Reply",
      "",
    ]);
    expect(matchIn("Read", "write")).toBeNull();
    expect(matchIn("Read", "")).toBeNull();
  });
});
