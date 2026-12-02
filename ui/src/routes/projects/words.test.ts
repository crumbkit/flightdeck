import { describe, expect, it } from "vitest";
import type { Change, Question, Task } from "@/api/projects";
import {
  ago,
  approvesOf,
  boardLabel,
  changesHeadline,
  commandOf,
  counted,
  gapOf,
  isLater,
  joined,
  livesIn,
  mountNameOf,
  questionsHeadline,
  tasksHeadline,
  waited,
} from "./words";

const task = (over: Partial<Task>): Task => ({
  path: "/tasks/x.md",
  title: "X",
  status: "open",
  parent: null,
  depth: 0,
  missing: false,
  claimed_by: null,
  due: null,
  summary: null,
  ...over,
});

const change = (over: Partial<Change>): Change => ({
  path: "/changes/x",
  title: "X",
  phase: "build",
  repository: "/repositories/crumbkit/board",
  pull_request: null,
  waits_on: null,
  owner: false,
  workspace: null,
  touched: null,
  task: null,
  ...over,
});

describe("words", () => {
  it("counts and joins as English does", () => {
    expect(counted(1, "task", "tasks")).toBe("1 task");
    expect(counted(0, "task", "tasks")).toBe("0 tasks");
    expect(joined(["a"])).toBe("a");
    expect(joined(["a", "b", "c"])).toBe("a, b and c");
  });

  it("says how long ago a time was", () => {
    const now = Date.parse("2026-11-23T12:00:00Z");
    expect(ago("2026-11-23T11:59:40Z", now)).toBe("20 s ago");
    expect(ago("2026-11-23T11:48:00Z", now)).toBe("12 min ago");
    expect(ago("2026-11-22T11:00:00Z", now)).toBe("yesterday");
    // Past 12 hours, a time counts calendar days in local time.
    const local = (day: number, hour: number) => new Date(2026, 10, day, hour, 0).toISOString();
    const morning = new Date(2026, 10, 23, 1, 30).getTime();
    expect(ago(local(22, 22), morning)).toBe("3 h ago");
    expect(ago(local(22, 10), morning)).toBe("yesterday");
    expect(ago(local(21, 23), morning)).toBe("2 days ago");
    expect(ago(local(20, 9), morning)).toBe("3 days ago");
    const evening = new Date(2026, 10, 23, 23, 0).getTime();
    expect(ago(local(23, 6), evening)).toBe("17 h ago");
    expect(ago("2026-11-01T11:00:00Z", now)).toBe("1 Nov");
    expect(waited("2026-11-22T10:00:00Z", now)).toEqual({ words: "waiting 26 h", long: true });
  });

  it("names the board and the folder a record lives in", () => {
    expect(boardLabel("/")).toBe("personal");
    expect(boardLabel("/team")).toBe("team");
    expect(livesIn("/tasks/a.md")).toBe("/tasks");
    expect(livesIn("/repos/notes-personal/tasks/a.md")).toBe("/repos/notes-personal");
    expect(mountNameOf("/repos/notes-shared/tasks/a.md")).toBe("notes-shared");
    expect(mountNameOf("/tasks/a.md")).toBeNull();
  });

  it("builds each button's command as Board takes it", () => {
    expect(
      commandOf({ action: "remove_task", project: "/projects/board.md", task: "/tasks/a.md" }),
    ).toEqual([
      "board",
      "projects",
      "edit",
      "--path",
      "/projects/board.md",
      "--remove-task",
      "/tasks/a.md",
    ]);
    expect(
      commandOf({
        action: "answer",
        question: "/projects/board/questions/q",
        option: "a",
        words: "  ",
        approves: null,
      }),
    ).toEqual([
      "board",
      "plans",
      "answer",
      "--path",
      "/projects/board/questions/q",
      "--option",
      "a",
    ]);
    expect(commandOf({ action: "open_checkout", checkout: "/srv/board" })).toEqual([
      "open",
      "/srv/board",
    ]);
  });

  it("finds the change whose plan an option's approves field names", () => {
    expect(
      approvesOf({ id: "a", text: "Approve it", approves: "/changes/typed-refs/plans/r1.md" }),
    ).toBe("/changes/typed-refs");
    expect(approvesOf({ id: "b", text: "Send it back with a note", approves: null })).toBeNull();
  });

  it("approves no change that only an option's words mention", () => {
    expect(
      approvesOf({ id: "b", text: "No, rework /changes/typed-refs first", approves: null }),
    ).toBeNull();
  });

  it("heads the task tree with its open, claimed and blocked counts", () => {
    const tasks = [
      task({ path: "/tasks/a.md" }),
      task({ path: "/tasks/b.md", depth: 1, status: "claimed" }),
      task({ path: "/tasks/c.md", depth: 1, status: "blocked" }),
      task({ path: "/tasks/d.md", depth: 1, status: "done" }),
      task({ path: "/repos/x/tasks/e.md", missing: true, title: null, status: null }),
    ];
    expect(tasksHeadline("board", tasks)).toBe(
      "board has 3 open tasks in 1 tree; 1 is claimed and 1 is blocked",
    );
  });

  it("heads the changes page with what is ready and what waits on you", () => {
    expect(
      changesHeadline([
        change({ phase: "land" }),
        change({ phase: "plan", owner: true, waits_on: "your approval" }),
        change({ phase: "done" }),
      ]),
    ).toBe("1 change is ready to land and 1 waits on your approval");
    expect(changesHeadline([change({ phase: "done" })])).toBe("No change is open");
  });

  it("heads the questions page with the change the oldest blocks", () => {
    const question = (path: string, asked: string, blocks: string | null): Question => ({
      path,
      question: path,
      asked,
      blocks,
      blocked_work: null,
      session: null,
      options: [],
      recommendation: null,
      why: null,
    });
    expect(
      questionsHeadline(
        "board",
        [
          question("/q/new", "2026-11-23T00:00:00Z", null),
          question("/q/old", "2026-11-21T00:00:00Z", "/changes/x"),
        ],
        [change({ path: "/changes/x", title: "the typed refs change" })],
      ),
    ).toBe("2 questions in board wait on you; the oldest blocks the typed refs change");
    const typed = { ...question("/q/old", "2026-11-21T00:00:00Z", "/changes/x") };
    typed.question = "Approve the plan for typed refs on tasks?";
    expect(
      questionsHeadline(
        "board",
        [typed],
        [change({ path: "/changes/x", title: "A task names its records in a typed refs list" })],
      ),
    ).toBe(
      "1 question in board waits on you; it blocks a task names its records in a typed refs list",
    );
    expect(
      questionsHeadline(
        "board",
        [typed],
        [change({ path: "/changes/x", title: "Board.app shows the launcher" })],
      ),
    ).toBe("1 question in board waits on you; it blocks Board.app shows the launcher");
    expect(questionsHeadline("board", [], null)).toBe("No question in board waits on you");
  });

  it("says what fills a section that Board cannot fill yet, and that a failure is no link", () => {
    expect(gapOf("projects::changes::unlinked", "changes").state).toBe("not available yet");
    expect(isLater("projects::changes::unlinked")).toBe(true);
    expect(gapOf("plans::open::timeout", "questions")).toEqual({
      state: "could not be read on this poll",
      fills: "Board's plans plugin failed, so this poll has no questions.",
    });
    expect(gapOf("", "questions").fills).toBe("Board could not read the questions on this poll.");
    expect(isLater("plans::open::timeout")).toBe(false);
  });
});
