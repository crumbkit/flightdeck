import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import { describeFailure, isSignedOut } from "@/api/failure";
import {
  type AppTree,
  journeyBoardsQuery,
  journeysQuery,
  type Listed,
  type Node,
} from "@/api/journeys";
import { type Address, addressOf, journeysHref, replaceWith, ShownBoard } from "./address";
import "./journeys.css";
import {
  findJourney,
  folded,
  journeysIn,
  matchIn,
  type Narrowing,
  narrowed,
  narrows,
  rowsOf,
  statusOf,
  statusWords,
  type Tally,
  tally,
} from "./model";
import { Panel } from "./Panel";

/** Returns whether `error` is the server's failure with `code`. */
function failedWith(error: unknown, code: string): boolean {
  return (
    error instanceof ApiError &&
    error.failure.kind === "status" &&
    error.failure.problem?.code === code
  );
}

/** Returns whether `error` says that the board has no journeys plugin. */
function noPlugin(error: unknown): boolean {
  return failedWith(error, "flightdeck::journeys::no_plugin");
}

/** The known boards file, as the page names it. */
const knownFile = "~/.config/board/config.json";

/**
 * The board picker under the page's heading: a button that names the
 * board and opens the list of boards with their folders. With one board,
 * or when the known boards file cannot be read, the page only names the
 * board. Picking a board shows it at once; Enter or Escape closes the list
 * and gives the button focus again, as a click outside the list closes it.
 */
function BoardPicker({
  boards,
  shown,
  name,
  config,
  onPick,
}: {
  boards: Listed[];
  shown: Listed | undefined;
  name: string;
  config: string | null;
  onPick: (board: Listed) => void;
}) {
  const [open, setOpen] = useState(false);
  const list = useId();
  const group = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  useEffect(() => {
    if (!open) {
      return;
    }
    group.current?.querySelector<HTMLInputElement>("input:checked")?.focus();
    const away = (event: MouseEvent) => {
      if (!(event.target instanceof globalThis.Node && group.current?.contains(event.target))) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
        button.current?.focus();
      }
    };
    document.addEventListener("click", away);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("click", away);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  const folder = shown?.folder ?? null;
  if (boards.length <= 1 || config !== null) {
    return (
      <div className="jr-bp">
        <span className="jr-bp-static">
          <span className="jr-bp-k">Board</span> <b className="jr-bp-name">{name}</b>
        </span>
        {folder !== null && <span className="jr-bp-path">{folder}</span>}
        <span className="jr-cap">
          {config === null
            ? `the only board in ${knownFile}`
            : `Flightdeck cannot read ${knownFile}, so it shows only the board it started on.`}
        </span>
      </div>
    );
  }
  return (
    <div className="jr-bp" ref={group}>
      <button
        ref={button}
        type="button"
        className="jr-bp-btn transition-tint"
        aria-expanded={open}
        aria-controls={list}
        onClick={() => setOpen(!open)}
      >
        <span className="jr-bp-k">Board</span> <span className="jr-bp-name">{name}</span>
        <span className="jr-bp-caret" aria-hidden="true">
          ▼
        </span>
      </button>
      {folder !== null && <span className="jr-bp-path">{folder}</span>}
      <fieldset className="jr-bp-list" id={list} hidden={!open}>
        <legend>Boards in {knownFile}</legend>
        {boards.map((board, index) => (
          <label className="jr-bp-opt" key={`${board.name} ${board.folder ?? index}`}>
            <input
              type="radio"
              name={list}
              value={index}
              checked={board === shown}
              onChange={() => onPick(board)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  close();
                }
              }}
            />
            <span className="jr-bp-on">{board.name}</span>
            {board.folder !== null && <span className="jr-bp-op">{board.folder}</span>}
          </label>
        ))}
      </fieldset>
    </div>
  );
}

/** `text` with the first place that the filter's words match marked. */
function Marked({ text, words }: { text: string; words: string }) {
  const parts = matchIn(text, words);
  return parts === null ? (
    text
  ) : (
    <>
      {parts[0]}
      <mark>{parts[1]}</mark>
      {parts[2]}
    </>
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
  /** The address a journey's link keeps: the board and the filter. */
  address: Address;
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
        href={journeysHref({ ...tree.address, selected: path })}
        aria-current={current ? "true" : undefined}
      >
        <span className="jr-chev" aria-hidden="true" />
        <span className={`jr-dot jr-st-${status.kind}`} aria-hidden="true" />
        <span className={`jr-stword jr-${status.kind}`}>
          <span className="jr-w">{statusWords(status)}</span>
        </span>
        <span className="jr-lbl">
          <Marked text={node.title ?? node.name} words={tree.address.q} />
        </span>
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
  /** The page's query, which names the board, the filter and the selected journey. */
  query: string;
  /** Called when the server refuses the page's token. */
  onSignedOut: () => void;
};

/**
 * The words that a screen reader says when a journey is picked: its title
 * and its last result. Only these are live, so the panel is not read aloud
 * whole.
 */
function announced(node: Node): string {
  return `${node.title ?? node.name}, ${statusWords(statusOf(node.journey?.last ?? null))}`;
}

/**
 * The Journeys page: each app's journeys as the journeys plugin's tree,
 * from the app to where the user starts, then the steps they share, then
 * each journey with its last result, on the board the address names or
 * the board flightdeck started on. A side panel shows the selected
 * journey's steps and its last run. When flightdeck holds a tool, its
 * commands that no journey starts at show as gaps behind a toggle.
 */
export default function Journeys({ query, onSignedOut }: Props) {
  const address = addressOf(query);
  return (
    <ShownBoard value={address.board}>
      <Page address={address} onSignedOut={onSignedOut} />
    </ShownBoard>
  );
}

/** The Journeys page at `address`. */
function Page({ address, onSignedOut }: { address: Address; onSignedOut: () => void }) {
  const known = useQuery(journeyBoardsQuery());
  const listed = useQuery(journeysQuery(address.board));
  const refused = isSignedOut(listed.error) || isSignedOut(known.error);
  useEffect(() => {
    if (refused) {
      onSignedOut();
    }
  }, [refused, onSignedOut]);
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  const [gaps, setGaps] = useState(true);
  // The filter's words and the button's state live here as well as in the
  // address, so typing never waits for the address to change.
  const [narrowing, setNarrowing] = useState<Narrowing>({ q: address.q, only: address.only });
  // Another board, as when the person goes back to the one before, brings
  // its own filter from the address.
  const [board, setBoard] = useState(address.board);
  if (board !== address.board) {
    setBoard(address.board);
    setNarrowing({ q: address.q, only: address.only });
    setClosed(new Set());
  }
  const filter = useId();
  const panel = useRef<HTMLElement>(null);
  const selected = address.selected;
  useEffect(() => {
    if (selected !== null && window.matchMedia?.("(max-width: 1023px)").matches) {
      panel.current?.scrollIntoView({ block: "start" });
    }
  }, [selected]);
  const narrow = (next: Narrowing) => {
    setNarrowing(next);
    // The branches that hold a match open again.
    setClosed(new Set());
    replaceWith(journeysHref({ ...address, ...next }));
  };
  const boards = known.data?.boards ?? [];
  const shown = boards.find((board) =>
    address.board === null ? board.start : board.name === address.board,
  );
  const name = shown?.name ?? address.board ?? "";
  const pick = (picked: Listed) => {
    window.location.hash = journeysHref({ board: picked.start ? null : picked.name });
  };
  const all = listed.data?.apps ?? [];
  // The tool's app is listed even on a board that holds no journey.
  const held = journeysIn(all) > 0;
  const apps = narrowed(all, narrowing);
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
    address: { ...address, ...narrowing },
  };
  const hasGaps = all.some((app) => app.gaps !== null && app.gaps.length > 0);
  const found = selected === null ? null : findJourney(apps, selected);
  const hidden = found === null && selected !== null && findJourney(all, selected) !== null;
  const several = boards.length > 1 && known.data?.config === null;
  const noBoard = failedWith(listed.error, "flightdeck::journeys::no_board");
  return (
    <div className="jr">
      <div className="jr-head">
        <div>
          <h1>Journeys</h1>
          <div className="jr-sub">
            Each app's journeys, grouped by where the user starts and then by the steps they share.
            Pick a journey to read its steps and its last run.
          </div>
        </div>
        {known.data !== undefined && (
          <BoardPicker
            boards={boards}
            shown={shown}
            name={name}
            config={known.data.config}
            onPick={pick}
          />
        )}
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
      {listed.isError && !refused && noBoard && (
        <div role="alert" className="jr-note">
          <b className="jr-bad">Flightdeck cannot read the {name} board.</b>
          <br />
          Board says no board is at{" "}
          {shown?.folder == null ? "its folder" : <span className="jr-mono">{shown.folder}</span>}.
          Attach the drive that holds it, or pick another board.
        </div>
      )}
      {listed.isError && !refused && !noPlugin(listed.error) && !noBoard && (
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
      {listed.data !== undefined && !held && (
        <div className="jr-note">
          The {name} board has no journeys. A journey is a record under{" "}
          <span className="jr-mono">/journeys/&lt;app&gt;/</span> in the board it tests
          {several ? "; pick another board to see its journeys." : "."}
        </div>
      )}
      {listed.data !== undefined && held && (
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
            <div className="jr-fl">
              <div className="jr-fl-box">
                <label className="sr-only" htmlFor={filter}>
                  Filter journeys by title, file name or entry
                </label>
                <input
                  id={filter}
                  type="search"
                  placeholder="Filter by title, file name or entry"
                  value={narrowing.q}
                  autoComplete="off"
                  onChange={(event) => narrow({ ...narrowing, q: event.target.value })}
                />
                {narrowing.q !== "" && (
                  <button
                    type="button"
                    className="jr-fl-x"
                    aria-label="Clear the filter"
                    onClick={(event) => {
                      narrow({ ...narrowing, q: "" });
                      event.currentTarget.parentElement?.querySelector("input")?.focus();
                    }}
                  >
                    ×
                  </button>
                )}
              </div>
              <button
                type="button"
                className="jr-btn transition-tint"
                aria-pressed={narrowing.only}
                onClick={() => narrow({ ...narrowing, only: !narrowing.only })}
              >
                Failed or not run
              </button>
              <span className="jr-fl-n" role="status">
                {journeysIn(apps)} of {journeysIn(all)} journeys
              </span>
            </div>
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
                <div className="jr-nomatch">
                  <p>
                    {narrowing.q.trim() === ""
                      ? "No journey on this board failed or has not run."
                      : `No journey on this board matches “${narrowing.q.trim()}”${narrowing.only ? " among those that failed or have not run" : ""}.`}
                  </p>
                  <button
                    type="button"
                    className="jr-btn transition-tint"
                    onClick={() => {
                      narrow({ q: "", only: false });
                      document.getElementById(filter)?.focus();
                    }}
                  >
                    {narrowing.q.trim() === ""
                      ? "Show every journey"
                      : `Clear the filter${narrowing.only ? " and show every journey" : ""}`}
                  </button>
                </div>
              ) : (
                <ul>
                  {apps.map((app) => (
                    <App key={app.app} app={app} tree={tree} gaps={gaps && !narrows(narrowing)} />
                  ))}
                </ul>
              )}
            </nav>
            <span aria-live="polite" className="sr-only">
              {found === null ? "" : `Selected: ${announced(found.node)}`}
            </span>
            <aside ref={panel} className="jr-panel" aria-label="Selected journey">
              {found === null ? (
                <div className="jr-empty">
                  {selected === null || hidden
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
