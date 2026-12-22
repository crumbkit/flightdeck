import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import { describeFailure, isSignedOut } from "@/api/failure";
import { type AppTree, journeysQuery, type Node } from "@/api/journeys";
import { hrefOf } from "@/lib/place";
import "./journeys.css";
import { findJourney, folded, rowsOf, statusOf, statusWords, type Tally, tally } from "./model";
import { Panel } from "./Panel";

/** Returns whether `error` says that the board has no journeys plugin. */
function noPlugin(error: unknown): boolean {
  return (
    error instanceof ApiError &&
    error.failure.kind === "status" &&
    error.failure.problem?.code === "flightdeck::journeys::no_plugin"
  );
}

/** A branch's counts: its journeys, how many passed and failed, and the app's gaps. */
function Counts({ tally: counts, gaps }: { tally: Tally; gaps?: number | undefined }) {
  return (
    <span className="jr-counts">
      <span>
        {counts.journeys} {counts.journeys === 1 ? "journey" : "journeys"}
      </span>
      <span className="jr-p">{counts.passed} passed</span>
      <span className={counts.failed > 0 ? "jr-f" : "jr-p"}>{counts.failed} failed</span>
      {gaps !== undefined && (
        <span className="jr-g">
          {gaps} {gaps === 1 ? "gap" : "gaps"}
        </span>
      )}
    </span>
  );
}

/** An entry's words: a command's tool name quietly, then its words in mono, or a route in mono. */
function EntryLabel({ entry, app }: { entry: string; app: string }) {
  const words = entry.startsWith(`${app} `) ? entry.slice(app.length + 1) : null;
  return words === null ? (
    <span className="jr-mono">{entry}</span>
  ) : (
    <>
      <span className="jr-grp">{app}</span> <span className="jr-mono">{words}</span>
    </>
  );
}

type Tree = {
  open: (key: string) => boolean;
  toggle: (key: string) => void;
  selected: string | null;
};

/** A branch's row and, when it is open, the rows below it. */
function Branch({
  id,
  label,
  counts,
  className,
  tree,
  children,
}: {
  id: string;
  label: ReactNode;
  counts: ReactNode;
  className: string;
  tree: Tree;
  children: ReactNode;
}) {
  const open = tree.open(id);
  const list = useId();
  return (
    <li className={className}>
      <button
        type="button"
        className="jr-node transition-tint"
        aria-expanded={open}
        aria-controls={list}
        onClick={() => tree.toggle(id)}
      >
        <span className="jr-chev" aria-hidden="true">
          ▶
        </span>
        <span className="jr-lbl">{label}</span>
        {counts}
      </button>
      <ul id={list} hidden={!open}>
        {children}
      </ul>
    </li>
  );
}

/** A journey's row: its last result and title, which selects it. */
function Leaf({ node, tree }: { node: Node; tree: Tree }) {
  const status = statusOf(node.journey?.last ?? null);
  const path = node.path ?? "";
  const current = tree.selected === path;
  return (
    <li className="jr-leaf">
      <a
        className="jr-node transition-tint"
        href={hrefOf({ view: "journeys", selected: path })}
        aria-current={current ? "true" : undefined}
      >
        <span className="jr-chev" aria-hidden="true" />
        <span className={`jr-dot jr-st-${status.kind}`} aria-hidden="true" />
        <span className={`jr-stword jr-${status.kind}`}>
          <span className="jr-w">{statusWords(status)}</span>
        </span>
        <span className="jr-lbl">{node.title ?? node.name}</span>
      </a>
    </li>
  );
}

/** The rows of `nodes`, each branch folded with the chain below it. */
function Nodes({ nodes, at, tree }: { nodes: Node[]; at: string; tree: Tree }) {
  return nodes.map((node) => {
    if (node.kind === "journey") {
      return <Leaf key={node.path ?? node.name} node={node} tree={tree} />;
    }
    const row = folded(node);
    const id = `${at}/${row.labels.map((each) => `${each.kind}:${each.name}`).join("/")}`;
    const label = row.labels.map((each, index) => (
      <span key={`${each.kind}:${each.name}`}>
        {index > 0 && (
          <span className="jr-arrow" aria-hidden="true">
            {" → "}
          </span>
        )}
        {each.title ?? each.name}
        {each.kind === "steps" && <span className="jr-kind"> shared steps</span>}
      </span>
    ));
    return (
      <Branch
        key={id}
        id={id}
        label={label}
        counts={<Counts tally={tally(node)} />}
        className={row.labels[0]?.kind === "steps" ? "jr-shared" : ""}
        tree={tree}
      >
        <Nodes nodes={row.children} at={id} tree={tree} />
      </Branch>
    );
  });
}

/** One app's branch: its entries and its commands with no journey, by name, and what the plugin could not read. */
function App({ app, tree, gaps }: { app: AppTree; tree: Tree; gaps: boolean }) {
  const total = app.tree.reduce<Tally>(
    (sum, node) => {
      const each = tally(node);
      return {
        journeys: sum.journeys + each.journeys,
        passed: sum.passed + each.passed,
        failed: sum.failed + each.failed,
      };
    },
    { journeys: 0, passed: 0, failed: 0 },
  );
  const id = `app:${app.app}`;
  return (
    <Branch
      id={id}
      label={app.app}
      counts={<Counts tally={total} gaps={app.gaps === null ? undefined : app.gaps.length} />}
      className="jr-app"
      tree={tree}
    >
      {rowsOf(app).map((row) => {
        if (row.kind === "gap") {
          return (
            <li key={`gap:${row.name}`} className="jr-gap" hidden={!gaps}>
              <div className="jr-node">
                <span className="jr-chev" aria-hidden="true" />
                <span className="jr-lbl">
                  <EntryLabel entry={row.name} app={app.app} />
                </span>
              </div>
            </li>
          );
        }
        const entry = `${id}/entry:${row.name}`;
        return (
          <Branch
            key={entry}
            id={entry}
            label={<EntryLabel entry={row.name} app={app.app} />}
            counts={<Counts tally={tally(row.node)} />}
            className="jr-entry"
            tree={tree}
          >
            <Nodes nodes={row.node.children} at={entry} tree={tree} />
          </Branch>
        );
      })}
      {app.problems.length > 0 && (
        <li className="jr-problems">
          The plugin could not read{" "}
          {app.problems.map((problem, index) => (
            <span key={problem.path}>
              {index > 0 && "; "}
              <code>{problem.path}</code>: {problem.message}
            </span>
          ))}
        </li>
      )}
    </Branch>
  );
}

/** Returns the id of every branch of `apps`, as the tree names them. */
function branchIds(apps: AppTree[]): string[] {
  const ids: string[] = [];
  const walk = (nodes: Node[], at: string) => {
    for (const node of nodes) {
      if (node.kind === "journey") {
        continue;
      }
      const row = folded(node);
      const id = `${at}/${row.labels.map((each) => `${each.kind}:${each.name}`).join("/")}`;
      ids.push(id);
      walk(row.children, id);
    }
  };
  for (const app of apps) {
    for (const entry of app.tree) {
      const id = `app:${app.app}/entry:${entry.name}`;
      ids.push(id);
      walk(entry.children, id);
    }
  }
  return ids;
}

type Props = {
  /** The selected journey's path, which the address keeps, or null. */
  selected: string | null;
  /** Called when the server refuses the page's token. */
  onSignedOut: () => void;
};

/**
 * The Journeys page: each app's journeys as the journeys plugin's tree,
 * from the app to where the user starts, then the steps they share, then
 * each journey with its last result. A side panel shows the selected
 * journey's steps and its last run. When flightdeck holds a tool, its
 * commands that no journey starts at show as gaps behind a toggle.
 */
/**
 * The words that a screen reader says when a journey is picked: its title
 * and its last result. Only these are live, so the panel is not read aloud
 * whole.
 */
function announced(node: Node): string {
  return `${node.title ?? node.name}, ${statusWords(statusOf(node.journey?.last ?? null))}`;
}

export default function Journeys({ selected, onSignedOut }: Props) {
  const listed = useQuery(journeysQuery());
  const refused = isSignedOut(listed.error);
  useEffect(() => {
    if (refused) {
      onSignedOut();
    }
  }, [refused, onSignedOut]);
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  const [gaps, setGaps] = useState(true);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    if (selected !== null && window.matchMedia?.("(max-width: 1023px)").matches) {
      panel.current?.scrollIntoView({ block: "start" });
    }
  }, [selected]);
  const apps = listed.data?.apps ?? [];
  const tree: Tree = {
    open: (key) => !closed.has(key),
    toggle: (key) => {
      const next = new Set(closed);
      if (!next.delete(key)) {
        next.add(key);
      }
      setClosed(next);
    },
    selected,
  };
  const hasGaps = apps.some((app) => app.gaps !== null && app.gaps.length > 0);
  const found = selected === null ? null : findJourney(apps, selected);
  return (
    <div className="jr">
      <div className="jr-head">
        <h1>Journeys</h1>
        <div className="jr-sub">
          Each app's journeys, grouped by where the user starts and then by the steps they share.
          Pick a journey to read its steps and its last run.
        </div>
      </div>
      {listed.isPending && (
        <p aria-busy="true" className="jr-cap">
          Asking Board for the journeys…
        </p>
      )}
      {listed.isError && !refused && noPlugin(listed.error) && (
        <div role="alert" className="jr-note">
          This board has no journeys plugin, so it shows no journeys. Upgrade Board to a release
          that has the journeys plugin and enable it in the board.
        </div>
      )}
      {listed.isError && !refused && !noPlugin(listed.error) && (
        <div role="alert" className="jr-row">
          <span className="jr-bad">{describeFailure(listed.error)}</span>
          <button
            type="button"
            className="jr-btn transition-tint"
            onClick={() => void listed.refetch()}
          >
            Try again
          </button>
        </div>
      )}
      {listed.data !== undefined && (
        <>
          <div className="jr-row" role="toolbar" aria-label="Tree controls">
            <button
              type="button"
              className="jr-btn transition-tint"
              onClick={() => setClosed(new Set())}
            >
              Expand all
            </button>
            <button
              type="button"
              className="jr-btn transition-tint"
              onClick={() => setClosed(new Set(branchIds(apps)))}
            >
              Collapse all
            </button>
            {hasGaps && (
              <button
                type="button"
                className="jr-btn transition-tint"
                aria-pressed={gaps}
                onClick={() => setGaps(!gaps)}
              >
                Show commands with no journey
              </button>
            )}
            <span className="jr-legend jr-cap">
              <span>
                <span className="jr-dot jr-st-passed" /> passed
              </span>
              <span>
                <span className="jr-dot jr-st-failed" /> failed
              </span>
              <span>
                <span className="jr-dot jr-st-blocked" /> blocked
              </span>
              <span>
                <span className="jr-dot jr-st-never" /> never run
              </span>
            </span>
          </div>
          <div className="jr-layout">
            <nav className="jr-tree" aria-label="Journeys">
              {apps.length === 0 ? (
                <p className="jr-empty">
                  The board holds no journey. A journey is a record at{" "}
                  <code>/journeys/&lt;app&gt;/&lt;name&gt;.md</code>.
                </p>
              ) : (
                <ul>
                  {apps.map((app) => (
                    <App key={app.app} app={app} tree={tree} gaps={gaps} />
                  ))}
                </ul>
              )}
            </nav>
            <span role="status" aria-live="polite" className="sr-only">
              {found === null ? "" : `Selected: ${announced(found.node)}`}
            </span>
            <aside ref={panel} className="jr-panel" aria-label="Selected journey">
              {found === null ? (
                <div className="jr-empty">
                  {selected === null
                    ? "Pick a journey in the tree to see its steps and its last run."
                    : `No journey is at ${selected} any more.`}
                </div>
              ) : (
                <Panel key={selected ?? ""} found={found} />
              )}
            </aside>
          </div>
        </>
      )}
    </div>
  );
}
