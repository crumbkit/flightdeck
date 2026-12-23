import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { makeQueryClient } from "@/queryClient";
import reply from "../../../tests/fixtures/journeys.json";
import Journeys from "./Journeys";

const records: Record<string, string> = {
  "/journeys/shelf/a-missing-book-is-named.md": `---
$type: journeys/journey/v1
title: A reader who asks for a book that is not there is told which id was missing
actor: reader at a terminal
changes: reads
---

## Steps

use: /journeys/shelf/steps/find-a-book.md word=garden

### 3. Show the book

\`\`\`console
$ shelf books show {book}
\`\`\`

### 4. Show a book that does not exist

\`\`\`console
$ shelf books show 999999
\`\`\`
`,
  "/journeys/shelf/steps/find-a-book.md": `---
$type: journeys/steps/v1
title: A reader finds a book on the shelf by a word of its title
---

## Steps

### 1. List the books on the shelf

\`\`\`console
$ shelf books list --json
\`\`\`
`,
};

/**
 * A reply from a later plugin, with a node kind, a surface, a changes value
 * and an outcome that this page does not know.
 */
const later = {
  tool: null,
  apps: [
    {
      app: "shelf",
      folder: "/journeys/shelf",
      journeys: 1,
      tree: [
        {
          kind: "entry",
          name: "shelf books list",
          path: null,
          title: null,
          journeys: 1,
          journey: null,
          children: [
            {
              kind: "lane",
              name: "books-lane",
              path: null,
              title: "The books lane",
              journeys: 1,
              children: [
                {
                  kind: "journey",
                  name: "a-missing-book-is-named",
                  path: "/journeys/shelf/a-missing-book-is-named.md",
                  title:
                    "A reader who asks for a book that is not there is told which id was missing",
                  journeys: 1,
                  children: [],
                  journey: {
                    surface: "tui",
                    changes: "archives",
                    last: {
                      run: "/suites/journeys-shelf/runs/r1",
                      outcome: "flaky",
                      finished: null,
                      note: "passed on the second try",
                      evidence: null,
                    },
                  },
                },
              ],
              journey: null,
            },
          ],
        },
      ],
      gaps: null,
      problems: [],
    },
  ],
};

/** A journey leaf named `name` that never ran. */
function leaf(name: string) {
  return {
    kind: "journey",
    name,
    path: `/journeys/shelf/${name}.md`,
    title: name,
    journeys: 1,
    children: [],
    journey: { surface: "cli", changes: "reads", last: null },
  };
}

/** One app whose two entries differ only in punctuation. */
const lookalikes = {
  tool: null,
  apps: [
    {
      app: "shelf",
      folder: "/journeys/shelf",
      journeys: 2,
      tree: [
        {
          kind: "entry",
          name: "/shelf/books/list",
          path: null,
          title: null,
          journeys: 1,
          children: [leaf("a")],
          journey: null,
        },
        {
          kind: "entry",
          name: "shelf books list",
          path: null,
          title: null,
          journeys: 1,
          children: [leaf("b")],
          journey: null,
        },
      ],
      gaps: null,
      problems: [],
    },
  ],
};

/** Answers the journeys routes with `tree`, or with `failure` for the tree. */
function stubServer(failure: object | null = null, tree: object = reply) {
  vi.stubGlobal("fetch", async (path: string) => {
    if (path === "/api/journeys") {
      return failure === null ? Response.json(tree) : Response.json(failure, { status: 502 });
    }
    const asked = new URLSearchParams(path.split("?")[1]).get("path") ?? "";
    const text = records[asked];
    return text === undefined
      ? Response.json(
          {
            schema: "crumbkit/failure/v1",
            code: "flightdeck::journeys::not_found",
            message: "gone",
          },
          { status: 404 },
        )
      : Response.json({ schema: "flightdeck/journey-record/v1", path: asked, text });
  });
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
}

function renderPage(selected: string | null = null) {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <Journeys selected={selected} onSignedOut={() => {}} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("the Journeys page", () => {
  it("draws each app, entry, shared steps record and journey with its last result", async () => {
    stubServer();
    renderPage();

    const tree = await screen.findByRole("navigation", { name: "Journeys" });
    expect(within(tree).getByRole("button", { name: /^shelf\d/ })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    expect(
      within(tree).getByText("A reader finds a book on the shelf by a word of its title"),
    ).toBeVisible();
    expect(within(tree).getByText("shared steps", { exact: false })).toBeVisible();
    const missing = within(tree).getByRole("link", {
      name: /A reader who asks for a book that is not there/,
    });
    expect(missing).toHaveTextContent("failed, product");
    expect(within(tree).getByRole("link", { name: /an empty shelf/ })).toHaveTextContent(
      "never run",
    );
    expect(within(tree).getByRole("link", { name: /pages through a shelf/ })).toHaveTextContent(
      "blocked",
    );
    expect(missing).toHaveAttribute(
      "href",
      "#/journeys?selected=%2Fjourneys%2Fshelf%2Fa-missing-book-is-named.md",
    );
  });

  it("hides the tool's commands with no journey behind the toggle", async () => {
    stubServer();
    renderPage();

    const gap = await screen.findByText("books summarize");
    expect(gap).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Show commands with no journey" }));
    expect(gap).not.toBeVisible();
  });

  it("collapses every branch below the apps and opens them again", async () => {
    stubServer();
    renderPage();

    const entry = await screen.findByRole("button", { name: /^shelf books list/ });
    await userEvent.click(screen.getByRole("button", { name: "Collapse all" }));
    expect(entry).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(screen.getByRole("button", { name: "Expand all" }));
    expect(entry).toHaveAttribute("aria-expanded", "true");
  });

  it("shows the selected journey's last run, its shared steps and the step that failed", async () => {
    stubServer();
    renderPage("/journeys/shelf/a-missing-book-is-named.md");

    const panel = await screen.findByRole("complementary", { name: "Selected journey" });
    expect(
      // This stub serves no run, so the sentence names the step by its title.
      await within(panel).findByText(
        "Failed at “Show a book that does not exist”; the product was at fault",
      ),
    ).toBeVisible();
    expect(
      within(panel).getByText("/suites/journeys-shelf/runs/20261222T0300Z-5e1f"),
    ).toBeVisible();
    expect(within(panel).getByText("2026-12-22 03:04 UTC")).toBeVisible();
    expect(await within(panel).findByText("$ shelf books list --json")).toBeVisible();
    const failed = within(panel).getByText("Show a book that does not exist");
    expect(failed.closest("li")).toHaveClass("bad");
    expect(within(panel).getByText("reader at a terminal")).toBeVisible();
  });

  it("says when a journey was never run", async () => {
    stubServer();
    renderPage("/journeys/shelf/an-empty-shelf-says-so.md");

    const panel = await screen.findByRole("complementary", { name: "Selected journey" });
    expect(await within(panel).findByText("Never run")).toBeVisible();
  });

  it("shows a kind, surface, change and outcome that a later plugin adds as plain words", async () => {
    stubServer(null, later);
    renderPage("/journeys/shelf/a-missing-book-is-named.md");

    const tree = await screen.findByRole("navigation", { name: "Journeys" });
    expect(within(tree).getByRole("button", { name: /^The books lane/ })).toBeVisible();
    expect(within(tree).getByRole("link", { name: /told which id was missing/ })).toHaveTextContent(
      "unknown result",
    );
    const panel = screen.getByRole("complementary", { name: "Selected journey" });
    expect(within(panel).getByText("The last run's outcome is flaky")).toBeVisible();
    expect(within(panel).getByText("passed on the second try")).toBeVisible();
    expect(within(panel).getByText("archives")).toBeVisible();
    expect(within(panel).getByText("tui")).toBeVisible();
  });

  it("gives each branch's list its own id, even when two branches differ only in punctuation", async () => {
    stubServer(null, lookalikes);
    renderPage();

    const tree = await screen.findByRole("navigation", { name: "Journeys" });
    const controls = within(tree)
      .getAllByRole("button")
      .map((button) => button.getAttribute("aria-controls") ?? "");
    expect(controls).toHaveLength(3);
    expect(new Set(controls).size).toBe(controls.length);
    for (const id of controls) {
      expect(document.getElementById(id)).not.toBeNull();
    }
  });

  it("announces only the picked journey's title and result, and does not make the panel live", async () => {
    stubServer();
    renderPage("/journeys/shelf/a-missing-book-is-named.md");

    const panel = await screen.findByRole("complementary", { name: "Selected journey" });
    expect(panel).not.toHaveAttribute("aria-live");
    expect(panel.closest("[aria-live]")).toBeNull();
    expect(screen.getByRole("status")).toHaveTextContent(
      "Selected: A reader who asks for a book that is not there is told which id was missing, failed, product",
    );
  });

  it("says that a board without the journeys plugin shows no journeys", async () => {
    stubServer({
      schema: "crumbkit/failure/v1",
      code: "flightdeck::journeys::no_plugin",
      message: "this board has no journeys plugin",
    });
    renderPage();

    expect(await screen.findByRole("alert")).toHaveTextContent("This board has no journeys plugin");
  });
});
