import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { isSignedOut } from "@/api/failure";
import { type ProjectRow, projectsQuery, type Status } from "@/api/projects";
import { useNow } from "@/clock";
import { go, hrefOf } from "@/lib/place";
import { CallFailure } from "./Frame";
import { Chip, Seg } from "./parts";
import { ago, boardCaption, boardLabel, counted, dayOf, nameOf, statusTone } from "./words";

/** One realm's card: the realm's own row and the rows below it. */
type Realm = { realm: string; head: ProjectRow | null; rows: ProjectRow[] };

/** Groups `rows`, which the list orders by realm, into one card per realm. */
function realmsOf(rows: ProjectRow[]): Realm[] {
  const realms: Realm[] = [];
  for (const row of rows) {
    let realm = realms.at(-1);
    if (realm === undefined || realm.realm !== row.realm) {
      realm = { realm: row.realm, head: null, rows: [] };
      realms.push(realm);
    }
    if (row.depth === 0 && row.path === row.realm) {
      realm.head = row;
    } else {
      realm.rows.push(row);
    }
  }
  return realms;
}

/** The last activity cell: when, or why a paused or dropped project stopped. */
function activity(row: ProjectRow, now: number): string {
  if (row.status !== "active" && row.status !== "done" && row.paused_reason !== null) {
    const when = row.last_activity === null ? "" : ` ${dayOf(row.last_activity)}`;
    return `${row.status}${when}: ${row.paused_reason}`;
  }
  return row.last_activity === null ? "none" : ago(row.last_activity, now);
}

/** The Changes cell: open changes and those ready to land, or that Board cannot list them yet. */
function changesWords(row: ProjectRow): string {
  if (row.changes === null) {
    return "not yet";
  }
  return row.landing !== null && row.landing > 0
    ? `${row.changes}, ${row.landing} to land`
    : String(row.changes);
}

/** A project's row: its name and title, status, repositories and counts. */
function Row({ row, now }: { row: ProjectRow; now: number }) {
  const href = hrefOf({
    view: "project",
    name: row.name,
    board: row.board === "/" ? null : row.board,
    page: "show",
    selected: null,
  });
  return (
    <tr>
      <td style={{ paddingLeft: `${row.depth * 22}px` }}>
        <a href={href}>{row.title}</a> <span className="pj-addr">{row.name}</span>
      </td>
      <td>
        <Chip tone={statusTone[row.status]}>{row.status}</Chip>
      </td>
      <td className="pj-addr">
        {row.repositories.length === 0
          ? "no repository"
          : row.repositories.map((remote) => remote.split("/").at(-1) ?? remote).join(", ")}
      </td>
      <td className="pj-num">{row.open_tasks}</td>
      <td className="pj-num">
        {row.questions > 0 ? (
          <Chip tone="amber">{counted(row.questions, "question", "questions")}</Chip>
        ) : (
          <span className="pj-cap">none</span>
        )}
      </td>
      <td className="pj-num">{changesWords(row)}</td>
      <td className="pj-cap">{activity(row, now)}</td>
    </tr>
  );
}

const statuses: Status[] = ["active", "paused", "done", "dropped"];

/** Returns the status word with a capital, such as `Paused`. */
function capital(status: string): string {
  return `${status.charAt(0).toUpperCase()}${status.slice(1)}`;
}

type Props = {
  /** The Board filter that the address keeps: a board's mount, or null for every board. */
  board: string | null;
  /** The Status filter that the address keeps, or null for active. */
  status: string | null;
  onSignedOut: () => void;
};

/**
 * The Projects page (artboard 40): what waits on you across every project,
 * the Board and Status filters, which the address keeps, a name filter,
 * and one card per realm with its projects, each child indented under its
 * parent. Every number is Board's.
 */
export function List({ board, status, onSignedOut }: Props) {
  const listed = useQuery(projectsQuery());
  const now = useNow(10_000, true);
  const [filter, setFilter] = useState("");
  const refused = isSignedOut(listed.error);
  useEffect(() => {
    if (refused) {
      onSignedOut();
    }
  }, [refused, onSignedOut]);
  const chosenStatus = statuses.find((each) => each === status) ?? "active";
  const data = listed.data;
  const words = filter.trim().toLowerCase();
  const shows = (row: ProjectRow) =>
    (board === null || row.board === board) &&
    // The Active view also lists paused projects, which are still in
    // flight, each under its parent.
    (row.status === chosenStatus || (chosenStatus === "active" && row.status === "paused")) &&
    (words === "" ||
      row.name.toLowerCase().includes(words) ||
      row.title.toLowerCase().includes(words));
  const realms = data === undefined ? [] : realmsOf(data.data);
  const choose = (next: { board?: string | null; status?: string | null }) =>
    go({
      view: "projects",
      board: next.board === undefined ? board : next.board,
      status: next.status === undefined ? status : next.status,
    });
  return (
    <div className="pj">
      <div className="pj-head">
        <div className="pj-sub">Projects</div>
        <h1>{data?.summary.headline ?? "Projects"}</h1>
        {data !== undefined && (
          <div className="pj-cap">
            Polled {ago(new Date(listed.dataUpdatedAt).toISOString(), now)} from{" "}
            <span className="pj-mono">board projects list --json</span>. Flightdeck stores none of
            these numbers.
          </div>
        )}
      </div>
      {listed.isPending && (
        <p aria-busy="true" className="pj-cap m-0">
          Asking Board for its projects…
        </p>
      )}
      {listed.error !== null && !refused && (
        <CallFailure
          error={listed.error}
          shown={data !== undefined}
          at={listed.dataUpdatedAt}
          onRetry={() => void listed.refetch()}
        />
      )}
      {data !== undefined && (
        <>
          <div className="pj-row pj-between">
            <div className="pj-row">
              <span className="pj-cap">Board</span>
              <Seg
                label="Board"
                chosen={board ?? "all"}
                choices={[
                  { key: "all", words: "All" },
                  ...data.summary.boards.map((each) => ({ key: each, words: boardLabel(each) })),
                ]}
                onChoose={(key) => choose({ board: key === "all" ? null : key })}
              />
              <span className="pj-cap ml-2">Status</span>
              <Seg
                label="Status"
                chosen={chosenStatus}
                choices={statuses.map((each) => {
                  const count = data.summary.statuses[each] ?? 0;
                  return {
                    key: each,
                    words: each === "active" ? capital(each) : `${capital(each)} · ${count}`,
                  };
                })}
                onChoose={(key) => choose({ status: key === "active" ? null : key })}
              />
            </div>
            <input
              className="pj-field"
              type="search"
              aria-label="Filter by name or title"
              placeholder="Filter by name or title"
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
            />
          </div>
          {realms.map((realm) => {
            const rows = realm.rows.filter(shows);
            const head = realm.head;
            if (rows.length === 0) {
              return null;
            }
            const realmBoard = head?.board ?? rows[0]?.board ?? "/";
            const realmName = head?.name ?? nameOf(realm.realm);
            return (
              <section key={realm.realm} aria-label={realmName} className="pj-card">
                <div className="pj-realm">
                  <h2>{realmName}</h2>
                  <span className="pj-cap">
                    realm · {boardCaption(realmBoard)} ·{" "}
                    <a
                      href={hrefOf({
                        view: "project",
                        name: realmName,
                        board: realmBoard === "/" ? null : realmBoard,
                        page: "show",
                        selected: null,
                      })}
                    >
                      {realm.realm.replace(/\.md$/, "")}
                    </a>
                    {head !== null &&
                      head.questions > 0 &&
                      ` · ${counted(head.questions, "question", "questions")} for you`}
                  </span>
                </div>
                <table className="pj-rt">
                  <thead>
                    <tr>
                      <th>Project</th>
                      <th>Status</th>
                      <th>Repositories</th>
                      <th className="pj-num">Open tasks</th>
                      <th className="pj-num">For you</th>
                      <th className="pj-num">Changes</th>
                      <th>Last activity</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((row) => (
                      <Row key={row.path} row={row} now={now} />
                    ))}
                  </tbody>
                </table>
              </section>
            );
          })}
          {realms.every((realm) => !realm.rows.some(shows)) && (
            <p className="pj-cap m-0">No project matches these filters.</p>
          )}
          <div className="pj-cap pj-foot">
            Each row is one row of <span className="pj-mono">projects.list</span>. A child project
            sits under its parent; a project with no parent is a realm and heads its own card. The
            Changes column fills once changes name their project (projects plugin PR 3).
          </div>
        </>
      )}
    </div>
  );
}
