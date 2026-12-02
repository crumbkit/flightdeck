import { useState } from "react";
import { codeOf, itemsOf, type ProjectShow, type Task } from "@/api/projects";
import { go, hrefOf } from "@/lib/place";
import { Crumbs } from "./Frame";
import { Act, Card, Chip, GapCard, Lab, Seg } from "./parts";
import { counted, dayOf, isOpen, livesIn, mountNameOf, tasksHeadline } from "./words";

/** The tone of each task status's chip. */
const taskTone: Record<string, "blue" | "amber" | "green" | undefined> = {
  claimed: "blue",
  blocked: "amber",
  done: "green",
};

type Which = "open" | "done" | "all";

/** Returns the tasks below the task at `at` in the tree's order: those deeper than it, up to the next of its depth. */
export function belowOf(tasks: Task[], at: number): Task[] {
  const root = tasks[at];
  if (root === undefined) {
    return [];
  }
  const rest = tasks.slice(at + 1);
  const end = rest.findIndex((task) => task.depth <= root.depth);
  return end === -1 ? rest : rest.slice(0, end);
}

/** Returns whether the tree keeps `task` under the choice `which` and the name filter `wanted`. */
function keeps(task: Task, which: Which, wanted: string): boolean {
  const status = which === "all" || (which === "open" ? isOpen(task) : task.status === "done");
  return status && (wanted === "" || (task.title ?? "").toLowerCase().includes(wanted));
}

/**
 * Returns the trees that stay folded: those the person folded, less each
 * one with a task below it that the name filter, or the Done or All
 * choice, keeps, so a search never hides what it finds.
 */
export function foldedNow(
  tasks: Task[],
  which: Which,
  words: string,
  folded: Set<string>,
): Set<string> {
  const wanted = words.trim().toLowerCase();
  if (wanted === "" && which === "open") {
    return folded;
  }
  const kept = new Set<string>();
  tasks.forEach((task, at) => {
    const found = belowOf(tasks, at).some((each) => !each.missing && keeps(each, which, wanted));
    if (folded.has(task.path) && !found) {
      kept.add(task.path);
    }
  });
  return kept;
}

/**
 * Returns the rows the tree shows: the tasks `which` keeps and the name
 * filter matches, and each task above a name match, with each task below
 * a tree that `foldedNow` keeps folded left out. A not-readable task always shows, since the person has
 * to act on it.
 */
export function visibleTasks(
  tasks: Task[],
  which: Which,
  words: string,
  folded: Set<string>,
): Task[] {
  const wanted = words.trim().toLowerCase();
  const shut = foldedNow(tasks, which, words, folded);
  const kept: Task[] = [];
  let hiddenBelow: number | null = null;
  tasks.forEach((task, at) => {
    if (hiddenBelow !== null && task.depth > hiddenBelow) {
      return;
    }
    hiddenBelow = null;
    if (shut.has(task.path)) {
      hiddenBelow = task.depth;
    }
    // A name search also keeps each task above a match, so the match shows
    // in its tree.
    const above =
      wanted !== "" &&
      belowOf(tasks, at).some((each) => !each.missing && keeps(each, which, wanted));
    if (task.missing || above || keeps(task, which, wanted)) {
      kept.push(task);
    }
  });
  return kept;
}

/** Returns the roots the tree folds at first: those with nothing claimed or blocked below them. */
export function quietRoots(tasks: Task[]): Set<string> {
  const quiet = new Set<string>();
  tasks.forEach((task, at) => {
    const below = belowOf(tasks, at);
    const busy = below.some((each) => each.status === "claimed" || each.status === "blocked");
    if (task.depth === 0 && !task.missing && below.length > 0 && !busy) {
      quiet.add(task.path);
    }
  });
  return quiet;
}

/** The words of a task's Claimed by cell. */
function claimedWords(task: Task): string {
  return task.claimed_by === null ? "nobody" : task.claimed_by;
}

/** The selected task's panel: where it lives, what is open below it, and its buttons. */
function Selected({ task, tasks, shown }: { task: Task; tasks: Task[]; shown: ProjectShow }) {
  const [title, setTitle] = useState<string | null>(null);
  const at = tasks.indexOf(task);
  const below = belowOf(tasks, at).filter(isOpen);
  const blocked = below.filter((each) => each.status === "blocked").length;
  const questions = (itemsOf(shown.questions) ?? []).filter(
    (question) => question.blocks === task.path || question.blocked_work === task.path,
  );
  const changes = itemsOf(shown.changes);
  const started = changes?.find((change) => change.task === task.path) ?? null;
  let changeWords = "not linked yet";
  if (started !== null) {
    changeWords = started.title;
  } else if (changes !== null) {
    changeWords = "none started";
  }
  const mount = (itemsOf(shown.repos) ?? []).flatMap((repo) => repo.mounts)[0]?.path ?? null;
  const name = shown.project.name;
  const roots = tasks.filter((each) => each.depth === 0 && !each.missing);
  const tree = roots.indexOf(task);
  const ordinals = ["first", "second", "third", "fourth", "fifth"];
  const rootWords =
    task.depth === 0
      ? `this project's ${ordinals[tree] ?? `number ${tree + 1}`} tree`
      : "a task below one of this project's trees";
  return (
    <Card label="Selected task">
      <Lab>Selected task</Lab>
      <div className="pj-title">{task.title}</div>
      <dl className="pj-kv">
        <dt>Path</dt>
        <dd className="pj-mono pj-small">{task.path}</dd>
        <dt>{task.depth === 0 ? "Root of" : "Sits in"}</dt>
        <dd>{rootWords}</dd>
        <dt>Open below it</dt>
        <dd>
          {below.length === 0 && "none"}
          {below.length > 0 &&
            [counted(below.length, "task", "tasks"), blocked > 0 ? `${blocked} blocked` : ""]
              .filter((part) => part !== "")
              .join(", ")}
        </dd>
        <dt>Change</dt>
        <dd>
          <a
            href={hrefOf({
              view: "project",
              name,
              board: boardOf(shown),
              page: "changes",
              selected: null,
            })}
          >
            {changeWords}
          </a>
        </dd>
        <dt>Questions</dt>
        <dd>
          <a
            href={hrefOf({
              view: "project",
              name,
              board: boardOf(shown),
              page: "questions",
              selected: null,
            })}
          >
            {questions.length === 0
              ? "none waits on you"
              : `${questions.length} ${questions.length === 1 ? "waits" : "wait"} on you`}
          </a>
        </dd>
        <dt>Due</dt>
        <dd>{task.due === null ? "none" : dayOf(task.due)}</dd>
      </dl>
      {task.summary !== null && <div className="pj-lede">{task.summary}</div>}
      <div className="pj-row mt-1">
        {mount !== null && title === null && (
          <button
            type="button"
            className="pj-btn"
            title={`argv: board changes start --mount ${mount} --task ${task.path} --title ...`}
            onClick={() => setTitle(task.title ?? "")}
          >
            Start a change for it
          </button>
        )}
        <Act action={{ action: "claim", task: task.path }}>Claim it</Act>
      </div>
      {mount !== null && title !== null && (
        <div className="pj-confirm">
          <label className="flex flex-col gap-1">
            <span>The change's title</span>
            <input
              className="pj-field"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
            />
          </label>
          {title.trim() !== "" && (
            <Act
              action={{ action: "start_change", mount, task: task.path, title: title.trim() }}
              confirm
              primary
            >
              Start the change
            </Act>
          )}
          <button type="button" className="pj-ghost self-start" onClick={() => setTitle(null)}>
            Cancel
          </button>
        </div>
      )}
      <div className="pj-cap">
        {mount === null
          ? "No repository of this project has a mount on this Mac, so no change can start here."
          : "Start a change asks for a title and shows the command before it runs."}
      </div>
    </Card>
  );
}

/** Returns the nested board the page's links keep: null for the board itself. */
function boardOf(shown: ProjectShow): string | null {
  return shown.project.board === "/" ? null : shown.project.board;
}

/** A not-readable task's row: its path, why, and Remove from project, which asks first. */
function MissingRow({ task, project }: { task: Task; project: string }) {
  const mount = mountNameOf(task.path);
  return (
    <tr className="pj-miss">
      <td>
        <span className="pj-tw" aria-hidden="true">
          !
        </span>
        Not readable: <span className="pj-mono">{task.path}</span>
      </td>
      <td>
        <Chip tone="red">missing</Chip>
      </td>
      <td colSpan={3} className="pj-cap">
        <span className="pj-row">
          {mount === null
            ? "No mount reaches it on this Mac"
            : `No mount named ${mount} on this Mac`}
          <Act action={{ action: "remove_task", project, task: task.path }} confirm>
            Remove from project
          </Act>
        </span>
      </td>
    </tr>
  );
}

type Props = {
  shown: ProjectShow;
  board: string | null;
  selected: string | null;
  refetch: () => void;
};

/**
 * The Task tree page (artboard 42): the project's tasks in tree order,
 * filtered to open, done or all and by name, each root folding its tree,
 * a task that cannot be read with Remove from project, and the selected
 * task with Start a change for it and Claim it.
 */
export function Tasks({ shown, board, selected, refetch }: Props) {
  const [which, setWhich] = useState<Which>("open");
  const [words, setWords] = useState("");
  const tasks = itemsOf(shown.tasks);
  const [folded, setFolded] = useState<Set<string>>(() => quietRoots(tasks ?? []));
  const name = shown.project.name;
  if (tasks === null) {
    return (
      <>
        <div className="pj-head">
          <Crumbs shown={shown} board={board} section="Task tree" />
          <h1>Board could not read the tasks of {name}</h1>
        </div>
        <GapCard
          title="Task tree"
          what="tasks"
          code={codeOf(shown.tasks) ?? ""}
          onRetry={refetch}
        />
      </>
    );
  }
  const readable = tasks.filter((task) => !task.missing);
  const open = readable.filter(isOpen).length;
  const done = readable.filter((task) => task.status === "done").length;
  const rows = visibleTasks(tasks, which, words, folded);
  const shut = foldedNow(tasks, which, words, folded);
  const chosen =
    tasks.find((task) => task.path === selected && !task.missing) ??
    tasks.find((task) => task.depth === 0 && !task.missing) ??
    null;
  const fold = (path: string) => {
    const next = new Set(folded);
    if (shut.has(path)) {
      next.delete(path);
    } else {
      next.add(path);
    }
    setFolded(next);
  };
  return (
    <>
      <div className="pj-head">
        <Crumbs shown={shown} board={board} section="Task tree" />
        <h1>{tasksHeadline(name, tasks)}</h1>
      </div>
      <div className="pj-row pj-between">
        <div className="pj-row">
          <Seg
            label="Tasks"
            chosen={which}
            choices={[
              { key: "open", words: `Open · ${open}` },
              { key: "done", words: `Done · ${done}` },
              { key: "all", words: `All · ${readable.length}` },
            ]}
            onChoose={setWhich}
          />
          <span className="pj-cap">
            Tree order follows <span className="pj-mono">parent</span>. Each root task is one the
            project lists.
          </span>
        </div>
        <input
          className="pj-field"
          type="search"
          aria-label="Filter tasks"
          placeholder="Filter tasks"
          value={words}
          onChange={(event) => setWords(event.target.value)}
        />
      </div>
      <div className="pj-split">
        <Card label="Task tree">
          <table className="pj-tt">
            <thead>
              <tr>
                <th>Task</th>
                <th>Status</th>
                <th>Claimed by</th>
                <th>Due</th>
                <th>Lives in</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((task) => {
                if (task.missing) {
                  return <MissingRow key={task.path} task={task} project={shown.project.path} />;
                }
                const at = tasks.indexOf(task);
                const parent = belowOf(tasks, at).length > 0;
                const isFolded = shut.has(task.path);
                return (
                  <tr key={task.path} className={task === chosen ? "pj-sel" : undefined}>
                    <td style={{ paddingLeft: `${task.depth * 22}px` }}>
                      {parent ? (
                        <button
                          type="button"
                          className="pj-tw"
                          aria-expanded={!isFolded}
                          aria-label={`${isFolded ? "Unfold" : "Fold"} ${task.title ?? task.path}`}
                          onClick={() => fold(task.path)}
                        >
                          {isFolded ? "▸" : "▾"}
                        </button>
                      ) : (
                        <span className="pj-tw" aria-hidden="true" />
                      )}
                      <a
                        href={hrefOf({
                          view: "project",
                          name,
                          board,
                          page: "tasks",
                          selected: task.path,
                        })}
                        aria-current={task === chosen ? "true" : undefined}
                        onClick={(event) => {
                          event.preventDefault();
                          go({ view: "project", name, board, page: "tasks", selected: task.path });
                        }}
                      >
                        {task.title ?? task.path}
                      </a>
                    </td>
                    <td>
                      <Chip tone={taskTone[task.status ?? ""]}>{task.status ?? "open"}</Chip>
                    </td>
                    <td className="pj-cap">{claimedWords(task)}</td>
                    <td className="pj-cap">{task.due === null ? "none" : dayOf(task.due)}</td>
                    <td className="pj-addr">{livesIn(task.path)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {rows.length === 0 && <div className="pj-cap">No task matches these filters.</div>}
        </Card>
        {chosen !== null && (
          <Selected key={chosen.path} task={chosen} tasks={tasks} shown={shown} />
        )}
      </div>
      <div className="pj-cap pj-foot">
        The tree is the <span className="pj-mono">tasks</span> section of{" "}
        <span className="pj-mono">projects.show</span>: each row carries its path, title, status,
        parent and depth. A task in a notes repository keeps its mount path.
      </div>
    </>
  );
}
