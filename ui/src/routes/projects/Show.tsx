import { useState } from "react";
import {
  type Change,
  codeOf,
  itemsOf,
  type ProjectShow,
  type Question,
  type Repository,
  type Task,
} from "@/api/projects";
import { useNow } from "@/clock";
import { hrefOf } from "@/lib/place";
import { Crumbs, useLastGood } from "./Frame";
import { Act, Card, Chip, GapCard, Lab } from "./parts";
import {
  ago,
  boardCaption,
  counted,
  dayOf,
  isLater,
  isOpen,
  mountNameOf,
  readyToLand,
  statusTone,
} from "./words";

/** Returns the twisty of a task tree row: open or shut for a root, none below. */
function twisty(depth: number, open: boolean): string {
  if (depth !== 0) {
    return "";
  }
  return open ? "▾" : "▸";
}

/** Returns who made a decision, after its day: you for the owner. */
function byWords(by: string | null): string {
  if (by === null) {
    return "";
  }
  return by === "owner" ? " · you" : ` · ${by}`;
}

/** The tone of each change phase's chip. */
export const phaseTone: Record<string, "green" | "blue" | undefined> = {
  land: "green",
  review: "blue",
  build: "blue",
};

/** Returns the remote of a repository record's path, such as `crumbkit/board`. */
export function remoteOf(path: string): string {
  return path.replace(/^\/repositories\//, "");
}

/** The repository's row: where this Mac has it, its open changes, and the button that opens or mounts it. */
function RepositoryRow({ repo, gaps }: { repo: Repository; gaps: boolean }) {
  const mount = repo.mounts[0];
  const follows =
    mount?.follow === null || mount?.follow === undefined ? "" : `, follows ${mount.follow}`;
  let where = "no checkout on this Mac";
  if (mount !== undefined) {
    where = `mounted at ${mount.path}${follows}`;
  } else if (gaps) {
    where = "no mount in this board names it, so Flightdeck shows only its remote";
  }
  const checkout = mount?.checkout ?? null;
  return (
    <tr>
      <td className="pj-mono">{repo.remote}</td>
      <td className="pj-cap">
        {mount === undefined ? (
          where
        ) : (
          <>
            mounted at <span className="pj-mono">{mount.path}</span>
            {follows}
          </>
        )}
      </td>
      {!gaps && <td>{repo.open_changes ?? "not yet"}</td>}
      <td className="text-right">
        {mount === undefined && (
          <Act action={{ action: "mount", repository: repo.path }}>Mount it</Act>
        )}
        {mount !== undefined && checkout !== null && !gaps && (
          <Act action={{ action: "open_checkout", checkout }}>Open the checkout</Act>
        )}
      </td>
    </tr>
  );
}

/** The Repositories card. */
function Repositories({ shown, gaps }: { shown: ProjectShow; gaps: boolean }) {
  const repos = itemsOf(shown.repos);
  const code = codeOf(shown.repos);
  if (repos === null || code !== null) {
    return <GapCard title="Repositories" what="repositories" code={code ?? ""} />;
  }
  return (
    <Card label="Repositories">
      <Lab>Repositories · {repos.length}</Lab>
      <table>
        <thead>
          <tr>
            <th>Repository</th>
            <th>On this Mac</th>
            {!gaps && <th>Open changes</th>}
            <th>
              <span className="sr-only">Button</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {repos.map((repo) => (
            <RepositoryRow key={repo.path} repo={repo} gaps={gaps} />
          ))}
        </tbody>
      </table>
    </Card>
  );
}

/** A not-readable task: its path, why, and Remove from project. */
export function MissingTask({ task, project }: { task: Task; project: string }) {
  const mount = mountNameOf(task.path);
  return (
    <div className="pj-item">
      <div>
        Not readable: <span className="pj-mono">{task.path}</span>
        <div className="pj-cap">
          The project lists it, and{" "}
          {mount === null ? "no mount reaches it" : `no mount named ${mount} exists`} on this Mac.
          Board reports it as <span className="pj-mono">board::ref::dangling</span>.
        </div>
      </div>
      <Act action={{ action: "remove_task", project, task: task.path }} confirm>
        Remove from project
      </Act>
    </div>
  );
}

/** The Task tree card: every root with its open count, the first open, and the tasks that cannot be read. */
function TaskTree({ shown, board }: { shown: ProjectShow; board: string | null }) {
  const tasks = itemsOf(shown.tasks) ?? [];
  const tree = hrefOf({
    view: "project",
    name: shown.project.name,
    board,
    page: "tasks",
    selected: null,
  });
  const roots = tasks.filter((task) => task.depth === 0 && !task.missing);
  const below = (root: Task) => {
    const at = tasks.indexOf(root);
    const rest = tasks.slice(at + 1);
    const end = rest.findIndex((task) => task.depth === 0);
    return end === -1 ? rest : rest.slice(0, end);
  };
  // Every root shows; the rows left of the card's five go to the first
  // root's open children, in the tree's order.
  const room = Math.max(0, 5 - roots.length);
  const rows: { task: Task; depth: number; open: boolean; count: number | null }[] = [];
  roots.forEach((root, index) => {
    const descendants = below(root);
    const children = descendants.filter((task) => task.depth === 1 && isOpen(task));
    const open = index === 0 && room > 0 && children.length > 0;
    rows.push({ task: root, depth: 0, open, count: descendants.filter(isOpen).length });
    if (open) {
      for (const child of children.slice(0, room)) {
        rows.push({ task: child, depth: 1, open: false, count: null });
      }
    }
  });
  const shownRows = rows;
  const missing = tasks.filter((task) => task.missing);
  const total = shown.counts.tasks_open + shown.counts.tasks_done;
  return (
    <Card label="Task tree">
      <div className="pj-cardhead">
        <Lab>
          Task tree · {shown.counts.tasks_open} open of {total}
        </Lab>
        <a className="pj-cap" href={tree}>
          Open the tree
        </a>
      </div>
      <table>
        <tbody>
          {shownRows.map(({ task, depth, open, count }) => (
            <tr key={task.path}>
              <td style={{ paddingLeft: `${depth * 22}px` }}>
                <span className="pj-tw" aria-hidden="true">
                  {twisty(depth, open)}
                </span>
                {depth === 0 ? (
                  <a
                    href={hrefOf({
                      view: "project",
                      name: shown.project.name,
                      board,
                      page: "tasks",
                      selected: task.path,
                    })}
                  >
                    {task.title}
                  </a>
                ) : (
                  task.title
                )}
              </td>
              <td className="pj-cap">{count === null ? task.status : `${count} open`}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {missing.map((task) => (
        <MissingTask key={task.path} task={task} project={shown.project.path} />
      ))}
    </Card>
  );
}

/** The Tasks card of a page with sections Board cannot fill: the open count and the tasks that cannot be read. */
function TasksGapCard({ shown }: { shown: ProjectShow }) {
  const tasks = itemsOf(shown.tasks) ?? [];
  const missing = tasks.filter((task) => task.missing);
  return (
    <Card label="Tasks">
      <Lab>
        Tasks · {shown.counts.tasks_open} open
        {missing.length > 0 && `, ${missing.length} not readable`}
      </Lab>
      {missing.map((task) => (
        <MissingTask key={task.path} task={task} project={shown.project.path} />
      ))}
    </Card>
  );
}

/** A question's line on the project page: asked when, what it blocks, what it recommends. */
function QuestionItem({ question, href, now }: { question: Question; href: string; now: number }) {
  const blocks = question.blocks === null ? null : question.blocks;
  return (
    <div className="pj-item">
      <div>
        <a href={href}>{question.question}</a>
        <div className="pj-cap">
          Asked {ago(question.asked, now)}
          {blocks !== null && (
            <>
              {" · blocks "}
              <span className="pj-mono">{blocks}</span>
            </>
          )}
          {question.recommendation !== null && ` · recommends ${question.recommendation}`}
        </div>
      </div>
      <a
        className="pj-ghost"
        href={href}
        title={`argv: board plans answer --path ${question.path}`}
      >
        Answer
      </a>
    </div>
  );
}

/** The words after a change's phase: what it waits on, or that every gate passes. */
export function waitsWords(change: Change): string {
  if (readyToLand(change)) {
    return "every gate passes";
  }
  if (change.waits_on === null) {
    return change.workspace === null ? "waits on nothing" : "waits on nothing · workspace";
  }
  return `waits on ${change.waits_on}`;
}

/** A change's line on the project page. */
function ChangeItem({ change, href }: { change: Change; href: string }) {
  const pr = change.pull_request === null ? "" : ` #${change.pull_request}`;
  return (
    <div className="pj-item">
      <div>
        <a href={href}>{change.title}</a>
        <div className="pj-row" style={{ gap: "6px" }}>
          <Chip tone={phaseTone[change.phase]}>{change.phase}</Chip>
          <span className="pj-addr">
            {remoteOf(change.repository)}
            {pr}
          </span>
          {change.owner ? (
            <Chip tone="amber">waits on your approval</Chip>
          ) : (
            <span className="pj-cap">
              {waitsWords(change).replace(" · workspace", "")}
              {change.workspace !== null && (
                <>
                  {" · workspace "}
                  <span className="pj-mono">{change.workspace}</span>
                </>
              )}
            </span>
          )}
        </div>
      </div>
      {readyToLand(change) && (
        <Act action={{ action: "merge", change: change.path }} confirm>
          Merge
        </Act>
      )}
    </div>
  );
}

type Props = {
  shown: ProjectShow;
  board: string | null;
  at: number;
  refetch: () => void;
};

/**
 * The One project page (artboard 41): the project's record and status, a
 * headline that says what waits on you, its repositories, questions,
 * changes, decisions, task tree, child projects, workspaces and evals.
 * While Board cannot list the project's changes, the page reads as
 * artboard 45: each section Board cannot fill heads the page as one card
 * with its code and the work that fills it, and the page never hides a
 * section.
 */
export function Show({ shown, board, at, refetch }: Props) {
  // The clock ticks every 10 s, so a reply can be newer than its last tick.
  const now = Math.max(useNow(10_000, true), at);
  const [brief, setBrief] = useState(false);
  const [allDecisions, setAllDecisions] = useState(false);
  const lastQuestions = useLastGood(shown.questions, at);
  const name = shown.project.name;
  const place = (page: "tasks" | "changes" | "questions", selected: string | null = null) =>
    hrefOf({ view: "project", name, board, page, selected });
  const gaps = codeOf(shown.changes) !== null;
  const asked = itemsOf(shown.questions);
  const questions =
    asked === null ? null : [...asked].sort((a, b) => b.asked.localeCompare(a.asked));
  const changes = itemsOf(shown.changes);
  const decisions = itemsOf(shown.decisions);
  const children = itemsOf(shown.children);
  const openChanges = changes?.filter((change) => change.phase !== "done") ?? [];
  const later = (code: string | null) => code !== null && isLater(code);
  const questionsGap = (
    <GapCard
      key="questions"
      title="Questions"
      what="questions"
      code={codeOf(shown.questions) ?? ""}
      onRetry={refetch}
      lastAgo={
        lastQuestions === null ? undefined : ago(new Date(lastQuestions.at).toISOString(), now)
      }
      last={
        lastQuestions === null ? undefined : (
          <div className="pj-item">
            <div className="pj-cap">
              As of {ago(new Date(lastQuestions.at).toISOString(), now)}:{" "}
              {lastQuestions.items.map((question) => question.question).join(" · ")}
            </div>
          </div>
        )
      }
    />
  );
  const workspacesAndEvals = later(codeOf(shown.workspaces)) && later(codeOf(shown.evals));
  return (
    <>
      <div className="pj-head">
        <Crumbs shown={shown} board={board} />
        <div className="pj-row">
          <span className="pj-ref">{shown.project.path}</span>
          <span className="pj-cap">{boardCaption(shown.project.board)}</span>
          <Chip tone={statusTone[shown.project.status]}>{shown.project.status}</Chip>
          {shown.project.body !== null && (
            <button
              type="button"
              className="pj-link"
              aria-expanded={brief}
              onClick={() => setBrief(!brief)}
            >
              Read the brief and steps
            </button>
          )}
          {gaps && <span className="pj-cap">· polled {ago(new Date(at).toISOString(), now)}</span>}
        </div>
        <h1>{shown.headline}</h1>
        {brief && shown.project.body !== null && (
          <div className="pj-card">
            <pre className="pj-brief m-0">{shown.project.body}</pre>
          </div>
        )}
      </div>

      {gaps && (
        <>
          <GapCard title="Changes" what="changes" code={codeOf(shown.changes) ?? ""} />
          {codeOf(shown.workspaces) !== null && (
            <GapCard title="Workspaces" what="workspaces" code={codeOf(shown.workspaces) ?? ""} />
          )}
          {codeOf(shown.evals) !== null && (
            <GapCard title="Evals" what="evals" code={codeOf(shown.evals) ?? ""} />
          )}
          {questions === null && questionsGap}
          {decisions === null && (
            <GapCard title="Decisions" what="decisions" code={codeOf(shown.decisions) ?? ""} />
          )}
          {children === null && (
            <GapCard
              title="Child projects"
              what="child projects"
              code={codeOf(shown.children) ?? ""}
            />
          )}
        </>
      )}

      <Repositories shown={shown} gaps={gaps} />

      {gaps ? (
        <>
          {questions !== null && questions.length > 0 && (
            <Card label="Questions waiting on you">
              <div className="pj-cardhead">
                <Lab>Questions waiting on you · {questions.length}</Lab>
                <a className="pj-cap" href={place("questions")}>
                  Answer them
                </a>
              </div>
              {questions.map((question) => (
                <QuestionItem
                  key={question.path}
                  question={question}
                  href={place("questions", question.path)}
                  now={now}
                />
              ))}
            </Card>
          )}
          <TasksGapCard shown={shown} />
        </>
      ) : (
        <div className="pj-grid">
          <div className="pj-colm">
            {questions === null ? (
              questionsGap
            ) : (
              <Card label="Questions waiting on you">
                <div className="pj-cardhead">
                  <Lab>Questions waiting on you · {questions.length}</Lab>
                  <a className="pj-cap" href={place("questions")}>
                    Answer them
                  </a>
                </div>
                {questions.length === 0 && <div className="pj-cap">None waits on you.</div>}
                {questions.map((question) => (
                  <QuestionItem
                    key={question.path}
                    question={question}
                    href={place("questions", question.path)}
                    now={now}
                  />
                ))}
              </Card>
            )}
            <Card label="Changes">
              <div className="pj-cardhead">
                <Lab>Changes · {openChanges.length}</Lab>
                <a className="pj-cap" href={place("changes")}>
                  All changes by repository
                </a>
              </div>
              {openChanges.length === 0 && <div className="pj-cap">No open change.</div>}
              {openChanges.slice(0, 4).map((change) => (
                <ChangeItem key={change.path} change={change} href={place("changes")} />
              ))}
            </Card>
            {decisions === null ? (
              <GapCard title="Decisions" what="decisions" code={codeOf(shown.decisions) ?? ""} />
            ) : (
              <Card label="Decisions">
                <div className="pj-cardhead">
                  <Lab>Decisions · {decisions.length}</Lab>
                  {decisions.length > 2 && (
                    <button
                      type="button"
                      className="pj-cap pj-link"
                      aria-expanded={allDecisions}
                      onClick={() => setAllDecisions(!allDecisions)}
                    >
                      {allDecisions ? "The newest two" : "All decisions"}
                    </button>
                  )}
                </div>
                {decisions.length === 0 && <div className="pj-cap">No decision yet.</div>}
                {(allDecisions ? decisions : decisions.slice(0, 2)).map((decision) => (
                  <div key={decision.path} className="pj-item">
                    <div className="pj-clip">{decision.decision}</div>
                    <span className="pj-cap whitespace-nowrap">
                      {dayOf(decision.decided)}
                      {byWords(decision.by)}
                    </span>
                  </div>
                ))}
              </Card>
            )}
          </div>
          <div className="pj-colm">
            {codeOf(shown.tasks) === null ? (
              <TaskTree shown={shown} board={board} />
            ) : (
              <GapCard
                title="Task tree"
                what="tasks"
                code={codeOf(shown.tasks) ?? ""}
                onRetry={refetch}
              />
            )}
            {children === null ? (
              <GapCard
                title="Child projects"
                what="child projects"
                code={codeOf(shown.children) ?? ""}
              />
            ) : (
              <Card label="Child projects">
                <Lab>Child projects · {children.length}</Lab>
                {children.length === 0 && <div className="pj-cap">None.</div>}
                {children.map((child) => {
                  const childName =
                    child.name ?? child.path.replace(/^.*\//, "").replace(/\.md$/, "");
                  return (
                    <div key={child.path} className="pj-item">
                      <div>
                        <a
                          href={hrefOf({
                            view: "project",
                            name: childName,
                            board,
                            page: "show",
                            selected: null,
                          })}
                        >
                          {child.title}
                        </a>{" "}
                        <span className="pj-addr">{childName}</span>
                        <div className="pj-cap">
                          {child.tasks_open === null
                            ? null
                            : counted(child.tasks_open, "open task", "open tasks")}
                          {child.questions !== null &&
                            child.questions > 0 &&
                            ` · ${counted(child.questions, "question", "questions")} for you`}
                        </div>
                      </div>
                      <Chip tone={statusTone[child.status]}>{child.status}</Chip>
                    </div>
                  );
                })}
              </Card>
            )}
            {workspacesAndEvals ? (
              <Card label="Workspaces and evals">
                <Lab>Workspaces and evals</Lab>
                <div className="pj-cap">
                  Board links workspaces to a project in PR 6 and evals in PR 3 of the projects
                  plugin. Until then this page lists none.
                </div>
              </Card>
            ) : (
              <>
                {codeOf(shown.workspaces) !== null && (
                  <GapCard
                    title="Workspaces"
                    what="workspaces"
                    code={codeOf(shown.workspaces) ?? ""}
                  />
                )}
                {codeOf(shown.evals) !== null && (
                  <GapCard title="Evals" what="evals" code={codeOf(shown.evals) ?? ""} />
                )}
              </>
            )}
          </div>
        </div>
      )}

      <div className="pj-cap pj-foot">
        {gaps ? (
          <>
            Each section of <span className="pj-mono">projects.show</span> is always present. A
            section Board cannot fill reads <span className="pj-mono">{"{unavailable: code}"}</span>
            , and the page says what fills it. The page never hides a section.
          </>
        ) : (
          <>
            Every section is one field of{" "}
            <span className="pj-mono">board projects show --path {shown.project.path} --json</span>.
            Each item links by its board path.
          </>
        )}
      </div>
    </>
  );
}
