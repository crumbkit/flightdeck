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

/** Three boards, the first of which flightdeck started on. */
const threeBoards = {
  schema: "flightdeck/journey-boards/v1",
  boards: [
    { name: "shelf-board", folder: "~/Code/shelf-board", start: true },
    { name: "personal", folder: "~/Code/board", start: false },
    { name: "notes-archive", folder: "/Volumes/Archive/notes-archive", start: false },
  ],
  config: null,
};

/** The one board, as when the known boards file names no other. */
const oneBoard = { ...threeBoards, boards: threeBoards.boards.slice(0, 1) };

/** Every request the stub answered, by its address. */
let asked: string[] = [];

/**
 * Answers the journeys routes with `tree`, or with `failure` for the tree,
 * and the boards route with `boards`.
 */
function stubServer(
  failure: object | null = null,
  tree: object = reply,
  boards: object = threeBoards,
  status = 502,
) {
  asked = [];
  vi.stubGlobal("fetch", async (path: string) => {
    asked.push(path);
    const route = path.split("?")[0];
    if (route === "/api/journeys/boards") {
      return Response.json(boards);
    }
    if (route === "/api/journeys") {
      return failure === null ? Response.json(tree) : Response.json(failure, { status });
    }
    const record = new URLSearchParams(path.split("?")[1]).get("path") ?? "";
    const text = records[record];
    return text === undefined
      ? Response.json(
          {
            schema: "crumbkit/failure/v1",
            code: "flightdeck::journeys::not_found",
            message: "gone",
          },
          { status: 404 },
        )
      : Response.json({ schema: "flightdeck/journey-record/v1", path: record, text });
  });
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
}

function renderPage(selected: string | null = null, query = "") {
  const words = new URLSearchParams(query);
  if (selected !== null) {
    words.set("selected", selected);
  }
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <Journeys query={words.toString()} onSignedOut={() => {}} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
  window.location.hash = "";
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
    expect(
      screen.getByText(
        "Selected: A reader who asks for a book that is not there is told which id was missing, failed, product",
      ),
    ).toHaveAttribute("aria-live", "polite");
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

  it("names the board under the heading and opens its picker from the keyboard", async () => {
    stubServer();
    renderPage();

    const button = await screen.findByRole("button", { name: /^Board shelf-board/ });
    expect(screen.getByText("~/Code/shelf-board", { selector: ".jr-bp-path" })).toBeVisible();
    await userEvent.tab();
    expect(button).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(button).toHaveAttribute("aria-expanded", "true");
    const list = screen.getByRole("group", { name: "Boards in ~/.config/board/config.json" });
    const first = within(list).getByRole("radio", { name: /shelf-board/ });
    expect(first).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(within(list).getByRole("radio", { name: /personal/ })).toHaveFocus();
    expect(window.location.hash).toBe("#/journeys?board=personal");
    await userEvent.keyboard("{Enter}");
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(button).toHaveFocus();

    await userEvent.click(button);
    await userEvent.keyboard("{Escape}");
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(button).toHaveFocus();
  });

  it("asks for the tree of the board that the address names", async () => {
    stubServer();
    renderPage(null, "board=personal");

    expect(await screen.findByRole("button", { name: /^Board personal/ })).toBeVisible();
    expect(asked).toContain("/api/journeys?board=personal");
  });

  it("names the only board and offers no picker", async () => {
    stubServer(null, reply, oneBoard);
    renderPage();

    expect(await screen.findByText("the only board in ~/.config/board/config.json")).toBeVisible();
    expect(screen.queryByRole("button", { name: /^Board/ })).toBeNull();
  });

  it("says when the known boards file cannot be read", async () => {
    stubServer(null, reply, { ...oneBoard, config: "config.json is not a list of known boards" });
    renderPage();

    expect(
      await screen.findByText(
        "Flightdeck cannot read ~/.config/board/config.json, so it shows only the board it started on.",
      ),
    ).toBeVisible();
  });

  it("narrows the tree to the journeys whose title matches, marks the words and counts them", async () => {
    stubServer();
    renderPage();

    const filter = await screen.findByRole("searchbox", {
      name: "Filter journeys by title, file name or entry",
    });
    await userEvent.type(filter, "details");

    const tree = screen.getByRole("navigation", { name: "Journeys" });
    expect(within(tree).getAllByRole("link")).toHaveLength(1);
    expect(within(tree).getByText("details", { selector: "mark" })).toBeVisible();
    expect(screen.getByRole("status")).toHaveTextContent("1 of 7 journeys");
    expect(window.location.hash).toBe("#/journeys?q=details");
  });

  it("shows only the journeys that failed or have not run, and keeps the button in the address", async () => {
    stubServer();
    renderPage();

    const only = await screen.findByRole("button", { name: "Failed or not run" });
    expect(only).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(only);

    expect(only).toHaveAttribute("aria-pressed", "true");
    const tree = screen.getByRole("navigation", { name: "Journeys" });
    expect(within(tree).queryByRole("link", { name: /reads its details/ })).toBeNull();
    expect(within(tree).getByRole("link", { name: /an empty shelf/ })).toBeVisible();
    expect(screen.getByRole("status")).toHaveTextContent("5 of 7 journeys");
    expect(window.location.hash).toBe("#/journeys?only=failed-or-not-run");
  });

  it("keeps the board, the filter and the button from the address, as after a reload", async () => {
    stubServer();
    renderPage(null, "board=personal&q=shelf&only=failed-or-not-run");

    const filter = await screen.findByRole("searchbox");
    expect(filter).toHaveValue("shelf");
    expect(screen.getByRole("button", { name: "Failed or not run" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: /^Board personal/ })).toBeVisible();
    const leaf = within(screen.getByRole("navigation", { name: "Journeys" })).getAllByRole(
      "link",
    )[0];
    expect(leaf?.getAttribute("href")).toMatch(
      /^#\/journeys\?board=personal&q=shelf&only=failed-or-not-run&selected=/,
    );
  });

  it("says when no journey matches and clears the filter and the button", async () => {
    stubServer();
    renderPage(null, "q=refund&only=failed-or-not-run");

    expect(
      await screen.findByText(
        "No journey on this board matches “refund” among those that failed or have not run.",
      ),
    ).toBeVisible();
    await userEvent.click(
      screen.getByRole("button", { name: "Clear the filter and show every journey" }),
    );
    expect(screen.getByRole("status")).toHaveTextContent("7 of 7 journeys");
    expect(screen.getByRole("searchbox")).toHaveFocus();
  });

  it("says that a board with no journeys has none, and that another board can be picked", async () => {
    stubServer(null, { tool: null, apps: [] });
    renderPage();

    expect(await screen.findByText(/The shelf-board board has no journeys\./)).toHaveTextContent(
      "in the board it tests; pick another board to see its journeys.",
    );
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  it("says that a board has no journeys when only the tool's app is listed, with none", async () => {
    stubServer(null, {
      tool: "shelf",
      apps: [
        {
          app: "shelf",
          folder: "/journeys/shelf",
          journeys: 0,
          tree: [],
          gaps: ["shelf books list"],
          problems: [],
        },
      ],
    });
    renderPage();

    expect(await screen.findByText(/The shelf-board board has no journeys\./)).toBeVisible();
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  it("says when the picked board's folder holds no board", async () => {
    stubServer(
      {
        schema: "crumbkit/failure/v1",
        code: "flightdeck::journeys::no_board",
        message: "no board is at the folder of the notes-archive board",
      },
      reply,
      threeBoards,
      404,
    );
    renderPage(null, "board=notes-archive");

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Flightdeck cannot read the notes-archive board.");
    expect(alert).toHaveTextContent(
      "Board says no board is at /Volumes/Archive/notes-archive. Attach the drive that holds it, or pick another board.",
    );
  });
});
