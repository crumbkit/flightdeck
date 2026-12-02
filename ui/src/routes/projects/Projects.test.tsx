import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Place } from "@/lib/place";
import { makeQueryClient } from "@/queryClient";
import { boardProject, flightdeckProject, projectsList } from "../../../tests/fixtures/projects";
import Projects from "./Projects";
import { Result } from "./parts";

/** What the action route answers: the command that ran, and `changes approve` after an answer that approves. */
function ranAll(body: unknown) {
  const step = (argv: string[]) => ({ argv, ok: true, code: null, message: null, output: null });
  const approves =
    typeof body === "object" && body !== null && "approves" in body && body.approves !== null;
  return {
    steps: approves
      ? [
          step(["board", "plans", "answer"]),
          {
            ...step(["board", "changes", "approve", "--path", "/changes/typed-refs"]),
            output: { path: "/changes/typed-refs", state: "asked", effect: "20261202T0105Z-7c3e" },
          },
        ]
      : [step(["board", "ran"])],
  };
}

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
      const body: unknown = JSON.parse(String(init?.body));
      acted(body);
      return Response.json(ranAll(body));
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

const project = (name: string, page: "show" | "tasks" | "changes" | "questions") =>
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
        name: "4 projects wait on you: 6 questions to answer and 1 change ready to land",
      }),
    ).toBeVisible();
    const realm = screen.getByRole("region", { name: "crumbverse" });
    const board = within(realm).getByRole("link", { name: "Board keeps typed records in git" });
    expect(board).toHaveAttribute("href", "#/projects/board");
    expect(
      within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: "Active" }),
    ).toHaveAttribute("aria-pressed", "true");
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
  it("heads the page with Board's headline and offers each repository's checkout or mount", async () => {
    stubServer();
    renderPage(project("board", "show"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "board has 2 questions for you, 1 change ready to land and 12 open tasks",
      }),
    ).toBeVisible();
    const repos = screen.getByRole("region", { name: "Repositories" });
    expect(within(repos).getAllByRole("button", { name: "Open the checkout" })).toHaveLength(2);
    expect(within(repos).getByRole("button", { name: "Mount it" })).toHaveAttribute(
      "title",
      "argv: board mount add --repository /repositories/crumbkit/homebrew-tap",
    );
  });

  it("asks before Merge runs, showing the command, and runs it with the id its preview issued", async () => {
    const acted = stubServer();
    renderPage(project("board", "show"));

    const changes = await screen.findByRole("region", { name: "Changes" });
    await userEvent.click(within(changes).getByRole("button", { name: "Merge" }));
    const confirm = await within(changes).findByRole("group", { name: "Confirm the command" });
    expect(confirm).toHaveTextContent(
      "board github merge --change /changes/changes-open-within-budget",
    );
    expect(acted.mock.calls).toEqual([
      [{ preview: { action: "merge", change: "/changes/changes-open-within-budget" } }],
    ]);
    await userEvent.click(within(confirm).getByRole("button", { name: "Run it" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "merge",
        change: "/changes/changes-open-within-budget",
        confirmation: issuedId,
      }),
    );
  });

  it("removes a task that cannot be read with --remove-task, after asking", async () => {
    const acted = stubServer();
    renderPage(project("board", "show"));

    const tree = await screen.findByRole("region", { name: "Task tree" });
    const remove = within(tree).getByRole("button", { name: "Remove from project" });
    expect(remove.getAttribute("title")).toContain("--remove-task");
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

  it("heads the page with each section Board cannot fill and offers no checkout", async () => {
    stubServer();
    renderPage(project("flightdeck", "show"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "flightdeck has 2 questions for you and 9 open tasks; Board cannot list its changes yet",
      }),
    ).toBeVisible();
    const changes = screen.getByRole("region", { name: "Changes" });
    expect(changes).toHaveTextContent("Changes · not available yet");
    expect(changes).toHaveTextContent("projects::changes::unlinked");
    const questions = screen.getByRole("region", { name: "Questions" });
    expect(questions).toHaveTextContent("could not be read on this poll");
    expect(within(questions).getByRole("button", { name: "Try again" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Open the checkout" })).toBeNull();
    expect(screen.getByRole("button", { name: "Mount it" })).toBeVisible();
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
      "argv: board tasks claim --path /tasks/board-010-release.md",
    );
    const tree = screen.getByRole("region", { name: "Task tree" });
    expect(within(tree).getByText("Plan the release change")).toBeVisible();
    await userEvent.click(
      within(tree).getByRole("button", { name: "Fold Release Board 0.1.0 to colleagues" }),
    );
    expect(within(tree).queryByText("Plan the release change")).toBeNull();
  });

  it("starts a change for a task only after a title and a confirmation", async () => {
    const acted = stubServer();
    renderPage(project("board", "tasks"));

    const selected = await screen.findByRole("region", { name: "Selected task" });
    await userEvent.click(within(selected).getByRole("button", { name: "Start a change for it" }));
    const title = within(selected).getByRole("textbox", { name: "The change's title" });
    await userEvent.clear(title);
    await userEvent.type(title, "Release Board");
    await userEvent.click(within(selected).getByRole("button", { name: "Start the change" }));
    await userEvent.click(within(selected).getByRole("button", { name: "Run it" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "start_change",
        mount: "/repos/board",
        task: "/tasks/board-010-release.md",
        title: "Release Board",
      }),
    );
  });

  it("counts the changes in each phase and lists them by repository", async () => {
    stubServer();
    renderPage(project("board", "changes"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "1 change is ready to land and 1 waits on your approval",
      }),
    ).toBeVisible();
    const board = screen.getByRole("region", { name: "crumbkit/board" });
    expect(within(board).getByRole("button", { name: "Show the next step" })).toHaveAttribute(
      "title",
      "argv: board changes next --path /changes/a-task-names-its-records-in-a-typed-refs-list",
    );
    expect(screen.getByRole("region", { name: "crumbkit/homebrew-tap" })).toHaveTextContent(
      "No open change names this project and this repository.",
    );
  });

  it("answers with the chosen option, and approves the change the option names", async () => {
    const acted = stubServer();
    renderPage(project("board", "questions"));

    const card = await screen.findByRole("region", {
      name: "Approve the plan for typed refs on tasks?",
    });
    expect(within(card).getByRole("button", { name: "Choose an option first" })).toBeDisabled();
    await userEvent.click(within(card).getByRole("radio", { name: /^a\. Approve the plan/ }));
    expect(card).toHaveTextContent("Board then asks you for Touch ID");
    await userEvent.type(within(card).getByRole("textbox"), "Go ahead");
    await userEvent.click(within(card).getByRole("button", { name: "Answer with a" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "answer",
        question: "/projects/board/questions/typed-refs-plan",
        option: "a",
        words: "Go ahead",
        approves: "/changes/a-task-names-its-records-in-a-typed-refs-list",
      }),
    );
    expect(
      await within(card).findByText(
        "Board has asked for your approval of /changes/typed-refs; answer it with board answer 20261202T0105Z-7c3e approve, which asks for Touch ID.",
      ),
    ).toBeVisible();
  });

  it("answers an option that approves nothing without approving", async () => {
    const acted = stubServer();
    renderPage(project("board", "questions"));

    const card = await screen.findByRole("region", {
      name: "Does the 0.1.0 release ship Board.app for iPhone as well as the Mac?",
    });
    await userEvent.click(within(card).getByRole("radio", { name: /^b\./ }));
    expect(card).not.toHaveTextContent("Touch ID");
    await userEvent.click(within(card).getByRole("button", { name: "Answer with b" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith(expect.objectContaining({ option: "b", approves: null })),
    );
  });
});

describe("the result line of changes approve", () => {
  /** The reply of an answer whose approval ended in `state`. */
  function approved(state: string | null) {
    const refused = state === "refused";
    return {
      steps: [
        { argv: ["board", "plans", "answer"], ok: true, code: null, message: null, output: null },
        {
          argv: ["board", "changes", "approve", "--path", "/changes/typed-refs"],
          ok: !refused,
          code: refused ? "board::settings::refused" : null,
          message: refused ? "the owner refused the approval" : null,
          output:
            state === null
              ? { path: "/changes/typed-refs" }
              : { path: "/changes/typed-refs", state, effect: "20261202T0105Z-7c3e" },
        },
      ],
    };
  }

  it("names the pending effect to answer when the approval is asked", () => {
    render(<Result reply={approved("asked")} />);

    expect(
      screen.getByText(
        "Board has asked for your approval of /changes/typed-refs; answer it with board answer 20261202T0105Z-7c3e approve, which asks for Touch ID.",
      ),
    ).toBeVisible();
    expect(screen.queryByText(/Ran board changes approve/)).toBeNull();
  });

  it("says a state it does not know may leave the change unapproved, and marks it bad", () => {
    render(<Result reply={approved("expired")} />);

    const line = screen.getByText(
      "Board answered changes approve with state expired, which flightdeck does not know; the change may not be approved.",
    );
    expect(line).toHaveAttribute("data-ok", "false");
  });

  it("says an approval with no state may leave the change unapproved, and marks it bad", () => {
    render(<Result reply={approved(null)} />);

    const line = screen.getByText(
      "Board answered changes approve with no state; the change may not be approved.",
    );
    expect(line).toHaveAttribute("data-ok", "false");
  });

  it("says the approval was refused, with Board's code, when it is refused", () => {
    render(<Result reply={approved("refused")} />);

    const line = screen.getByText(
      "The approval of /changes/typed-refs was refused (board::settings::refused). The change is not approved.",
    );
    expect(line).toHaveAttribute("data-ok", "false");
    expect(screen.queryByText(/Ran board changes approve/)).toBeNull();
  });

  it("says the change is approved when it is approved", () => {
    render(<Result reply={approved("approved")} />);

    expect(screen.getByText("Approved /changes/typed-refs.")).toBeVisible();
  });

  it("keeps the plain line for a command that is no approval", () => {
    render(<Result reply={approved("approved")} />);

    expect(screen.getByText("Ran board plans answer.")).toBeVisible();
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
    expect(asked[0]).toMatch(/^Asked 2 h ago · blocks \/changes\/release-board-0-1-0/);
    expect(asked[1]).toMatch(/^Asked yesterday · blocks \/changes\/a-task-names/);
  });

  it("says in the selected task's panel what is open below it, its change and its question", async () => {
    stubServer();
    renderPage(project("board", "tasks"));

    const selected = await screen.findByRole("region", { name: "Selected task" });
    const value = (term: string) => within(selected).getByText(term).nextElementSibling;
    expect(value("Open below it")).toHaveTextContent(/^5 tasks, 1 blocked$/);
    expect(value("Change")).toHaveTextContent(/^none started$/);
    expect(within(selected).getByRole("link", { name: "none started" })).toHaveAttribute(
      "href",
      "#/projects/board/changes",
    );
    expect(value("Questions")).toHaveTextContent(/^1 waits on you$/);
  });

  it("names the change started for the selected task when Board links one", async () => {
    const linked: unknown = JSON.parse(
      JSON.stringify(boardProject).replace(
        '"touched":"2026-11-22T03:00:00Z","task":null',
        '"touched":"2026-11-22T03:00:00Z","task":"/tasks/board-010-release.md"',
      ),
    );
    vi.stubGlobal("fetch", async () => Response.json(linked));
    renderPage(project("board", "tasks"));

    const selected = await screen.findByRole("region", { name: "Selected task" });
    expect(within(selected).getByText("Change").nextElementSibling).toHaveTextContent(
      /^A task names its records in a typed refs list$/,
    );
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

  it("offers the changes done this week beside the open ones, and says when each moved", async () => {
    stubServer();
    renderPage(project("board", "changes"));

    const board = await screen.findByRole("region", { name: "crumbkit/board" });
    const which = within(board).getByRole("group", { name: "crumbkit/board changes" });
    expect(within(which).getByRole("button", { name: "Open" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(which).getByRole("button", { name: "Done this week · 6" })).toBeVisible();
    const merge = within(board).getByRole("button", { name: "Merge" }).closest("tr");
    expect(merge).toHaveTextContent("12 min ago");
  });

  it("heads the questions with the title of the change the oldest blocks, and keeps each option on its row", async () => {
    stubServer();
    renderPage(project("board", "questions"));

    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "2 questions in board wait on you; the oldest blocks a task names its records in a typed refs list",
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
    expect(within(answered).getByRole("button", { name: "All answers" })).toBeVisible();
  });
});
