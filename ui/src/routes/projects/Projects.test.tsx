import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type Place, placeOf } from "@/lib/place";
import { makeQueryClient } from "@/queryClient";
import { boardProject, flightdeckProject, projectsList } from "../../../tests/fixtures/projects";
import Projects from "./Projects";

/** What the action route answers: the one command that ran. */
const ran = {
  steps: [{ argv: ["board", "ran"], ok: true, code: null, message: null, output: null }],
};

/** The confirmation id that the stub's preview route issues. */
const issuedId = "0123456789abcdef0123456789abcdef";

/** Answers the projects routes with the fake board's documents, and records each action's and preview's body. */
function stubServer() {
  const acted = vi.fn();
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
    if (path === "/api/projects/previews") {
      acted({ preview: JSON.parse(String(init?.body)) });
      return Response.json({ argv: ["board", "previewed"], confirmation: issuedId });
    }
    if (path === "/api/projects/actions") {
      acted(JSON.parse(String(init?.body)));
      return Response.json(ran);
    }
    if (path === "/api/projects") {
      return Response.json(projectsList);
    }
    if (path.startsWith("/api/projects/flightdeck")) {
      return Response.json(flightdeckProject);
    }
    return Response.json(boardProject);
  });
  return acted;
}

type ProjectsPlace = Extract<Place, { view: "projects" } | { view: "project" }>;

function renderPage(place: ProjectsPlace, client = makeQueryClient()) {
  return render(
    <QueryClientProvider client={client}>
      <Projects place={place} onSignedOut={() => {}} />
    </QueryClientProvider>,
  );
}

const project = (name: string, page: "show" | "tasks" | "questions") =>
  ({ view: "project", name, board: null, page, selected: null }) as const;

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("Projects list", () => {
  it("heads the page with what waits on you and groups the projects by realm", async () => {
    stubServer();
    renderPage({ view: "projects", board: null, status: null });

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "4 projects wait on you: 6 questions to answer",
      }),
    ).toBeVisible();
    const realm = screen.getByRole("region", { name: "crumbverse" });
    const board = within(realm).getByRole("link", { name: "Board keeps typed records in git" });
    expect(board).toHaveAttribute("href", "#/projects/board");
    expect(
      within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: "Active" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(
      within(realm)
        .getAllByRole("columnheader")
        .map((each) => each.textContent),
    ).toEqual(["Project", "Status", "Repositories", "Open tasks", "For you", "Last activity"]);
    expect(
      screen.getByText(/^Each row is one row of/, { selector: ".pj-foot" }).textContent,
    ).toMatch(/a project with no parent is a realm and heads its own card\.$/);
  });

  it("filters the rows by name", async () => {
    stubServer();
    renderPage({ view: "projects", board: null, status: null });

    await screen.findByRole("region", { name: "crumbverse" });
    await userEvent.type(screen.getByRole("searchbox", { name: "Filter by name or title" }), "zzz");
    expect(screen.getByText("No project matches these filters.")).toBeVisible();
  });

  it("says that this Board has no projects plugin, with Board's code", async () => {
    vi.stubGlobal("fetch", async () =>
      Response.json(
        {
          code: "flightdeck::projects::no_plugin",
          message: "This Board has no projects plugin",
          fields: { board_code: "board::cli::usage" },
        },
        { status: 502 },
      ),
    );
    renderPage({ view: "projects", board: null, status: null });

    expect(await screen.findByText(/This Board has no projects plugin/)).toBeVisible();
    expect(screen.getByText("board::cli::usage")).toBeVisible();
  });
});

describe("One project", () => {
  it("heads the page with Board's headline and lists each repository by its remote alone", async () => {
    stubServer();
    renderPage(project("board", "show"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "board has 2 questions for you and 12 open tasks",
      }),
    ).toBeVisible();
    const repos = screen.getByRole("region", { name: "Repositories" });
    expect(repos).toHaveTextContent("Repositories · 3");
    expect(
      within(repos)
        .getAllByRole("row")
        .map((row) => row.textContent),
    ).toEqual(["crumbkit/board", "crumbkit/board-app", "crumbkit/homebrew-tap"]);
    expect(within(repos).queryByRole("button")).toBeNull();
  });

  it("shows its repositories, questions, decisions, task tree and child projects, and no other card", async () => {
    stubServer();
    renderPage(project("board", "show"));

    await screen.findByRole("region", { name: "Repositories" });
    expect(
      screen.getAllByRole("region").map((region) => region.getAttribute("aria-label")),
    ).toEqual([
      "Repositories",
      "Questions waiting on you",
      "Decisions",
      "Task tree",
      "Child projects",
    ]);
    const decisions = screen.getByRole("region", { name: "Decisions" });
    expect(decisions).toHaveTextContent("22 Nov · ana");
    expect(decisions).toHaveTextContent("22 Nov · release-agent");
  });

  it("opens the project's page at the address of the Changes page it once had", async () => {
    stubServer();
    const place = placeOf("#/projects/board/changes");
    if (place.view !== "project") {
      throw new Error("the address names no project");
    }
    renderPage(place);

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "board has 2 questions for you and 12 open tasks",
      }),
    ).toBeVisible();
    expect(screen.queryByRole("region", { name: "Changes" })).toBeNull();
  });

  it("removes a task that cannot be read with every other root task, after asking", async () => {
    const acted = stubServer();
    renderPage(project("board", "show"));

    const tree = await screen.findByRole("region", { name: "Task tree" });
    const remove = within(tree).getByRole("button", { name: "Remove from project" });
    expect(remove.getAttribute("title")).toContain(
      "--tasks '<every root task but /repos/notes-shared/tasks/tidy-the-plugin-index.md>'",
    );
    await userEvent.click(remove);
    await userEvent.click(await within(tree).findByRole("button", { name: "Run it" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "remove_task",
        project: "/projects/board.md",
        task: "/repos/notes-shared/tasks/tidy-the-plugin-index.md",
        confirmation: issuedId,
      }),
    );
  });

  it("keeps a failure card in the place of a section Board reports as unavailable, and draws the rest", async () => {
    stubServer();
    renderPage(project("flightdeck", "show"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "flightdeck has 2 questions for you and 9 open tasks",
      }),
    ).toBeVisible();
    const questions = screen.getByRole("region", { name: "Questions" });
    expect(questions).toHaveTextContent("could not be read on this poll");
    expect(questions).toHaveTextContent("plans::open::timeout");
    expect(within(questions).getByRole("button", { name: "Try again" })).toBeVisible();
    expect(
      screen.getAllByRole("region").map((region) => region.getAttribute("aria-label")),
    ).toEqual(["Repositories", "Questions", "Decisions", "Task tree", "Child projects"]);
  });

  it("gives every section its failure card when Board can fill none", async () => {
    const unavailable = { unavailable: "projects::show::failed" };
    const none = {
      ...boardProject,
      data: {
        ...boardProject.data,
        repos: unavailable,
        questions: unavailable,
        decisions: unavailable,
        tasks: unavailable,
        children: unavailable,
      },
    };
    vi.stubGlobal("fetch", async () => Response.json(none));
    renderPage(project("board", "show"));

    for (const name of ["Repositories", "Questions", "Decisions", "Task tree", "Child projects"]) {
      const card = await screen.findByRole("region", { name });
      expect(card).toHaveTextContent("could not be read on this poll");
      expect(card).toHaveTextContent("projects::show::failed");
    }
  });
});

describe("Project section pages", () => {
  it("draws the task tree, folds a root, and selects its first tree", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "board has 12 open tasks in 3 trees; 2 are claimed and 1 is blocked",
      }),
    ).toBeVisible();
    const selected = screen.getByRole("region", { name: "Selected task" });
    expect(within(selected).getByText("Release Board 0.1.0 to colleagues")).toBeVisible();
    expect(within(selected).getByRole("button", { name: "Claim it" })).toHaveAttribute(
      "title",
      "argv: board tasks claim --path /tasks/board-010-release.md '--person=<your login name>'",
    );
    const tree = screen.getByRole("region", { name: "Task tree" });
    expect(within(tree).getByText("Plan the release change")).toBeVisible();
    await userEvent.click(
      within(tree).getByRole("button", { name: "Fold Release Board 0.1.0 to colleagues" }),
    );
    expect(within(tree).queryByText("Plan the release change")).toBeNull();
  });

  it("offers Claim it as the selected task's only button, and no change", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    const selected = await screen.findByRole("region", { name: "Selected task" });
    expect(
      within(selected)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toEqual(["Claim it"]);
    expect(
      within(selected)
        .getAllByRole("term")
        .map((term) => term.textContent),
    ).toEqual(["Path", "Root of", "Open below it", "Questions", "Due"]);
    expect(within(selected).getByText("30 Nov")).toBeVisible();
  });

  it("answers with the chosen option and the words, and runs nothing else when the option approves a plan", async () => {
    const acted = stubServer();
    renderPage(project("board", "questions"));

    const card = await screen.findByRole("region", {
      name: "Approve the plan for typed refs on tasks?",
    });
    expect(within(card).getByRole("button", { name: "Choose an option first" })).toBeDisabled();
    await userEvent.click(within(card).getByRole("radio", { name: /^a\. Approve the plan/ }));
    expect(card).not.toHaveTextContent("Touch ID");
    await userEvent.type(within(card).getByRole("textbox"), "Go ahead");
    await userEvent.click(within(card).getByRole("button", { name: "Answer with a" }));
    expect(await within(card).findByText("Ran board ran.")).toBeVisible();
    expect(acted.mock.calls).toEqual([
      [
        {
          action: "answer",
          question: "/projects/board/questions/typed-refs-plan",
          option: "a",
          words: "Go ahead",
        },
      ],
    ]);
  });

  it("names what a question blocks as plain text", async () => {
    stubServer();
    renderPage(project("board", "questions"));

    const card = await screen.findByRole("region", {
      name: "Does the 0.1.0 release ship Board.app for iPhone as well as the Mac?",
    });
    expect(within(card).getByText("/tasks/board-010-release.md").tagName).toBe("SPAN");
    expect(within(card).queryByRole("link")).toBeNull();
  });
});

describe("the pages as the signed mockup draws them", () => {
  /** The mockup's clock: the fake board's documents were written for this time. */
  const mockupNow = new Date("2026-11-23T01:30:00Z");

  // The artboards count calendar days in a zone 11 hours ahead of UTC.
  const zone = process.env.TZ;

  beforeEach(() => {
    process.env.TZ = "Etc/GMT-11";
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(mockupNow);
  });

  afterEach(() => {
    vi.useRealTimers();
    process.env.TZ = zone;
  });

  it("names each repository without its owner, in full, and says how long ago a project moved", async () => {
    stubServer();
    renderPage({ view: "projects", board: null, status: null });

    const realm = await screen.findByRole("region", { name: "crumbverse" });
    const row = within(realm)
      .getByRole("link", { name: "Board keeps typed records in git" })
      .closest("tr");
    expect(row).not.toBeNull();
    expect(row).toHaveTextContent("board, board-app, homebrew-tap");
    expect(row).not.toHaveTextContent("crumbkit/");
    expect(row).toHaveTextContent("12 min ago");
  });

  it("lists every root task, the first open and the rest folded, and the newest question first", async () => {
    stubServer();
    renderPage(project("board", "show"));

    const tree = await screen.findByRole("region", { name: "Task tree" });
    const rows = within(tree)
      .getAllByRole("row")
      .map((row) => row.textContent);
    expect(rows).toEqual([
      "▾Release Board 0.1.0 to colleagues5 open",
      "Finish the installer for a personal boardclaimed",
      "Board.app passes its v12 frame checkblocked",
      "▸Board answers within the session budget3 open",
      "▸Board syncs every board often and safely1 open",
    ]);
    const questions = screen.getByRole("region", { name: "Questions waiting on you" });
    const asked = within(questions)
      .getAllByText(/^Asked /)
      .map((line) => line.textContent);
    expect(asked[0]).toMatch(/^Asked 2 h ago · blocks \/tasks\/board-010-release\.md/);
    expect(asked[1]).toMatch(/^Asked yesterday · blocks \/changes\/a-task-names/);
  });

  it("says in the selected task's panel what is open below it and its question", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    const selected = await screen.findByRole("region", { name: "Selected task" });
    const value = (term: string) => within(selected).getByText(term).nextElementSibling;
    expect(value("Open below it")).toHaveTextContent(/^5 tasks, 1 blocked$/);
    expect(value("Questions")).toHaveTextContent(/^1 waits on you$/);
  });

  it("folds a root with nothing claimed or blocked below it", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    const tree = await screen.findByRole("region", { name: "Task tree" });
    expect(
      within(tree).getByRole("button", { name: "Unfold Board syncs every board often and safely" }),
    ).toHaveAttribute("aria-expanded", "false");
    expect(within(tree).queryByText("Scan each push for secrets")).toBeNull();
    expect(
      within(tree).getByRole("button", { name: "Fold Board answers within the session budget" }),
    ).toHaveAttribute("aria-expanded", "true");
  });

  it("heads the questions with the path the oldest blocks, and keeps each option on its row", async () => {
    stubServer();
    renderPage(project("board", "questions"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "2 questions in board wait on you; the oldest blocks /changes/a-task-names-its-records-in-a-typed-refs-list",
      }),
    ).toBeVisible();
    const card = screen.getByRole("region", {
      name: "Does the 0.1.0 release ship Board.app for iPhone as well as the Mac?",
    });
    const recommended = within(card).getByRole("radio", { name: /^a\./ }).closest("label");
    expect(recommended).toHaveClass("pj-opt", "pj-opt-rec");
    expect(card).toHaveTextContent("Asked 2 h ago");
  });

  it("names the plugin that failed and shows the last good questions with their age", async () => {
    const [surface, evals] = boardProject.data.questions;
    const first = {
      ...flightdeckProject,
      data: {
        ...flightdeckProject.data,
        questions: [
          { ...surface, question: "Which surface hosts the project page?" },
          { ...evals, question: "What does an eval in production mean?" },
        ],
      },
    };
    let polls = 0;
    vi.stubGlobal("fetch", async () => {
      polls += 1;
      return Response.json(polls === 1 ? first : flightdeckProject);
    });
    const client = makeQueryClient();
    vi.setSystemTime(new Date("2026-11-23T01:27:00Z"));
    renderPage(project("flightdeck", "show"), client);
    await screen.findByRole("region", { name: "Questions waiting on you" });

    vi.setSystemTime(mockupNow);
    await act(() => client.refetchQueries());
    const questions = await screen.findByRole("region", { name: "Questions" });
    expect(questions).toHaveTextContent(
      "Board's plans plugin failed, so this poll has no questions. The last good list, from 3 min ago, is below.",
    );
    expect(questions).toHaveTextContent(
      "As of 3 min ago: Which surface hosts the project page? · What does an eval in production mean?",
    );
  });

  it("lists a paused project under its parent in the default Active view, and counts days by the calendar", async () => {
    stubServer();
    renderPage({ view: "projects", board: null, status: null });

    const home = await screen.findByRole("region", { name: "home" });
    const paused = within(home)
      .getByRole("link", { name: "Notes sync between both Macs" })
      .closest("tr");
    expect(paused).toHaveTextContent("paused 9 Nov: waits on the second Mac's rebuild");
    expect(within(home).queryByText("old-blog")).toBeNull();
    const realm = screen.getByRole("region", { name: "crumbverse" });
    const row = (title: string) => within(realm).getByRole("link", { name: title }).closest("tr");
    expect(row("Multiverse runs each task in its own workspace")).toHaveTextContent("yesterday");
    expect(row("Deadband keeps a busy Mac usable")).toHaveTextContent("3 days ago");
  });

  it("leaves the poll time out of the project page's header", async () => {
    stubServer();
    renderPage(project("board", "show"));

    await screen.findByRole("region", { name: "Task tree" });
    expect(screen.queryByText(/polled/)).toBeNull();
  });

  it("finds a task under a folded root by name, and lists as many done rows as Done counts", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    const tree = await screen.findByRole("region", { name: "Task tree" });
    await userEvent.type(screen.getByRole("searchbox", { name: "Filter tasks" }), "secret");
    expect(within(tree).getByText("Scan each push for secrets")).toBeVisible();
    expect(
      within(tree).getByRole("button", { name: "Fold Board syncs every board often and safely" }),
    ).toHaveAttribute("aria-expanded", "true");
    await userEvent.clear(screen.getByRole("searchbox", { name: "Filter tasks" }));

    const done = screen.getByRole("button", { name: /^Done · / });
    const count = Number(done.textContent?.replace(/^Done · /, ""));
    await userEvent.click(done);
    const rows = within(tree)
      .getAllByRole("row")
      .filter((each) => each.querySelector("td") !== null && !each.className.includes("pj-miss"));
    expect(rows).toHaveLength(count);
    expect(within(tree).getByText("Sync on an interval")).toBeVisible();
  });

  it("links every answer from the Answered this week card", async () => {
    stubServer();
    renderPage(project("board", "questions"));

    const answered = await screen.findByRole("region", { name: "Answered this week" });
    await userEvent.click(within(answered).getByRole("button", { name: "All answers" }));
    expect(within(answered).getByText("Where does a project record live?")).toBeVisible();
    expect(within(answered).getByText("question not found")).toBeVisible();
  });
});
