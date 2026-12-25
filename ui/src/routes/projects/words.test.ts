import { describe, expect, it } from "vitest";
import type { Question, Task } from "@/api/projects";
import table from "@/lib/shell-words.json";
import { shellDifferences } from "@/lib/shellCheck";
import {
  ago,
  boardLabel,
  commandOf,
  counted,
  gapOf,
  joined,
  lineOf,
  livesIn,
  mountNameOf,
  questionsHeadline,
  stepWords,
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
      "--tasks",
      "<every root task but /tasks/a.md>",
    ]);
    expect(
      commandOf({
        action: "answer",
        question: "/projects/board/questions/q",
        option: "a",
        words: "  ",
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
    expect(commandOf({ action: "claim", task: "/tasks/a.md" })).toEqual([
      "board",
      "tasks",
      "claim",
      "--path",
      "/tasks/a.md",
      "--person=<your login name>",
    ]);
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

  it("heads the questions page with the path the oldest blocks", () => {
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
      questionsHeadline("board", [
        question("/q/new", "2026-11-23T00:00:00Z", null),
        question("/q/old", "2026-11-21T00:00:00Z", "/tasks/x.md"),
      ]),
    ).toBe("2 questions in board wait on you; the oldest blocks /tasks/x.md");
    expect(
      questionsHeadline("board", [question("/q/old", "2026-11-21T00:00:00Z", "/tasks/x.md")]),
    ).toBe("1 question in board waits on you; it blocks /tasks/x.md");
    expect(
      questionsHeadline("board", [
        question("/q/new", "2026-11-23T00:00:00Z", "/tasks/x.md"),
        question("/q/old", "2026-11-21T00:00:00Z", null),
      ]),
    ).toBe("2 questions in board wait on you");
    expect(questionsHeadline("board", [])).toBe("No question in board waits on you");
  });

  it("says that a section the reply leaves out is not available, and names the plugin of a failure", () => {
    expect(gapOf("flightdeck::projects::section_missing", "decisions").state).toBe("not available");
    expect(gapOf("plans::open::timeout", "questions")).toEqual({
      state: "could not be read on this poll",
      fills: "Board's plans plugin failed, so this poll has no questions.",
    });
    expect(gapOf("", "questions").fills).toBe("Board could not read the questions on this poll.");
  });
});

describe("the lines of a button's command", () => {
  it("give each path of the board as one word in sh, bash, zsh and fish", () => {
    const cases = table.map(({ value }): [string, string[]] => [
      lineOf({ action: "remove_task", project: "/projects/home.md", task: `/tasks/${value}` }),
      [
        "board",
        "projects",
        "edit",
        "--path",
        "/projects/home.md",
        "--tasks",
        `<every root task but /tasks/${value}>`,
      ],
    ]);

    expect(shellDifferences(cases)).toEqual([]);
    expect(
      lineOf({
        action: "remove_task",
        project: "/projects/home.md",
        task: "/tasks/Jane's notes.md",
      }),
    ).toBe(
      "board projects edit --path /projects/home.md --tasks '<every root task but /tasks/Jane'\\''s notes.md>'",
    );
  });

  it("give the result's line of what ran, and of what failed, with each word as one word", () => {
    const argv = ["board", "tasks", "claim", "--path", "/tasks/a b.md"];
    const step = { argv, ok: true, code: null, message: null, output: null };

    expect(stepWords(step)).toBe("Ran board tasks claim --path '/tasks/a b.md'.");
    expect(stepWords({ ...step, ok: false, code: "tasks::claim::taken" })).toBe(
      "board tasks claim --path '/tasks/a b.md' failed with tasks::claim::taken. Nothing more ran.",
    );
    const ran = stepWords(step).slice("Ran ".length, -".".length);
    expect(shellDifferences([[ran, argv]])).toEqual([]);
  });
});

describe("a button's line with a task path", () => {
  it("gives the path as one word", () => {
    const task = "/tasks/a;echo two";

    expect(
      shellDifferences([
        [
          lineOf({ action: "claim", task }),
          ["board", "tasks", "claim", "--path", task, "--person=<your login name>"],
        ],
      ]),
    ).toEqual([]);
  });
});
