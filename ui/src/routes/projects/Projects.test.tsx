import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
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
            output: { path: "/changes/typed-refs", state: "asked" },
          },
        ]
      : [step(["board", "ran"])],
  };
}

/** Answers the projects routes with the fake board's documents, and records each action's body. */
function stubServer() {
  const acted = vi.fn();
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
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

function renderPage(place: ProjectsPlace) {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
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

  it("asks before Merge runs, showing the command", async () => {
    const acted = stubServer();
    renderPage(project("board", "show"));

    const changes = await screen.findByRole("region", { name: "Changes" });
    await userEvent.click(within(changes).getByRole("button", { name: "Merge" }));
    const confirm = within(changes).getByRole("group", { name: "Confirm the command" });
    expect(confirm).toHaveTextContent(
      "board github merge --change /changes/changes-open-within-budget",
    );
    expect(acted).not.toHaveBeenCalled();
    await userEvent.click(within(confirm).getByRole("button", { name: "Run it" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "merge",
        change: "/changes/changes-open-within-budget",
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
    await userEvent.click(within(tree).getByRole("button", { name: "Run it" }));
    await vi.waitFor(() =>
      expect(acted).toHaveBeenCalledWith({
        action: "remove_task",
        project: "/projects/board.md",
        task: "/repos/notes-shared/tasks/tidy-the-plugin-index.md",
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
        "Board is waiting for your Touch ID to approve /changes/typed-refs.",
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
  function approved(state: string) {
    return {
      steps: [
        { argv: ["board", "plans", "answer"], ok: true, code: null, message: null, output: null },
        {
          argv: ["board", "changes", "approve", "--path", "/changes/typed-refs"],
          ok: true,
          code: null,
          message: null,
          output: { path: "/changes/typed-refs", state },
        },
      ],
    };
  }

  it("says Board waits for Touch ID when the approval is asked", () => {
    render(<Result reply={approved("asked")} />);

    expect(
      screen.getByText("Board is waiting for your Touch ID to approve /changes/typed-refs."),
    ).toBeVisible();
    expect(screen.queryByText(/Ran board changes approve/)).toBeNull();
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
