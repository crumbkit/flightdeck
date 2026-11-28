import { useState } from "react";
import { type Change, codeOf, itemsOf, type ProjectShow, type Repository } from "@/api/projects";
import { useNow } from "@/clock";
import { hrefOf } from "@/lib/place";
import { Crumbs } from "./Frame";
import { Act, Card, Chip, GapCard, Lab, Seg } from "./parts";
import { phaseTone, remoteOf } from "./Show";
import { ago, changesHeadline, counted, readyToLand } from "./words";

const phases = ["plan", "build", "review", "land"] as const;

const weekMs = 7 * 24 * 3_600_000;

/** Returns the caption under a phase's count in the phase strip. */
export function phaseCaption(phase: (typeof phases)[number], changes: Change[]): string {
  const yours = changes.filter((change) => change.owner).length;
  if (changes.length === 0) {
    return "none";
  }
  if (yours > 0) {
    return `${yours} ${yours === 1 ? "waits" : "wait"} on you`;
  }
  if (phase === "land") {
    const ready = changes.filter(readyToLand).length;
    return ready === changes.length ? "every gate passes" : `${ready} ready to land`;
  }
  if (phase === "build") {
    const placed = changes.filter((change) => change.workspace !== null).length;
    return `${placed} ${placed === 1 ? "has" : "have"} a workspace`;
  }
  const first = changes.find((change) => change.waits_on !== null)?.waits_on;
  return first === undefined || first === null ? "waits on nothing" : `waits on ${first}`;
}

/** The Waits on cell: the owner's approval, the first missing check, or nothing. */
function WaitsOn({ change }: { change: Change }) {
  if (change.owner) {
    return <Chip tone="amber">your approval</Chip>;
  }
  return <span className="pj-cap">{change.waits_on ?? "nothing"}</span>;
}

/** A change's row, with Merge when every gate passes and Show the next step when it waits on you. */
function ChangeRow({ change, now }: { change: Change; now: number }) {
  return (
    <tr>
      <td>
        <a href={hrefOf({ view: "workflows", slug: null, selected: change.path })}>
          {change.title}
        </a>
      </td>
      <td>
        <Chip tone={phaseTone[change.phase]}>{change.phase}</Chip>
      </td>
      <td className="pj-addr">
        {change.pull_request === null ? "none" : `#${change.pull_request}`}
      </td>
      <td>
        <WaitsOn change={change} />
      </td>
      <td className="pj-addr">{change.workspace ?? "none"}</td>
      <td className="pj-cap">{change.touched === null ? "never" : ago(change.touched, now)}</td>
      <td className="text-right">
        {readyToLand(change) && (
          <Act action={{ action: "merge", change: change.path }} confirm>
            Merge
          </Act>
        )}
        {!readyToLand(change) && change.owner && (
          <Act action={{ action: "next", change: change.path }}>Show the next step</Act>
        )}
      </td>
    </tr>
  );
}

/** One repository's card: its open changes, or those done this week. */
function RepositoryChanges({
  repo,
  changes,
  now,
}: {
  repo: Repository;
  changes: Change[];
  now: number;
}) {
  const [which, setWhich] = useState<"open" | "done">("open");
  const open = changes.filter((change) => change.phase !== "done");
  const done = changes.filter(
    (change) =>
      change.phase === "done" &&
      change.touched !== null &&
      now - Date.parse(change.touched) <= weekMs,
  );
  const rows = which === "open" ? open : done;
  const mount = repo.mounts[0];
  return (
    <Card label={remoteOf(repo.path)}>
      <div className="pj-cardhead">
        <div className="pj-row">
          <Lab>
            {repo.remote} · {open.length}
          </Lab>
          {mount === undefined ? (
            <span className="pj-cap">no checkout on this Mac</span>
          ) : (
            <span className="pj-addr">{mount.path}</span>
          )}
        </div>
        {done.length > 0 && (
          <Seg
            label={`${repo.remote} changes`}
            chosen={which}
            choices={[
              { key: "open", words: "Open" },
              { key: "done", words: `Done this week · ${done.length}` },
            ]}
            onChoose={setWhich}
          />
        )}
      </div>
      {rows.length === 0 ? (
        <div className="pj-cap">
          {which === "open"
            ? "No open change names this project and this repository."
            : "No change landed this week."}
        </div>
      ) : (
        <table>
          <thead>
            <tr>
              <th>Change</th>
              <th>Phase</th>
              <th>Pull request</th>
              <th>Waits on</th>
              <th>Workspace</th>
              <th>Touched</th>
              <th>
                <span className="sr-only">Button</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((change) => (
              <ChangeRow key={change.path} change={change} now={now} />
            ))}
          </tbody>
        </table>
      )}
    </Card>
  );
}

type Props = {
  shown: ProjectShow;
  board: string | null;
  refetch: () => void;
};

/**
 * The Changes page (artboard 43): a strip that counts the open changes in
 * each phase, then one card per repository with its open changes, or
 * those done this week, Merge on a change whose every gate passes, and
 * Show the next step on one that waits on you.
 */
export function Changes({ shown, board, refetch }: Props) {
  const now = useNow(10_000, true);
  const changes = itemsOf(shown.changes);
  const repos = itemsOf(shown.repos) ?? [];
  if (changes === null) {
    return (
      <>
        <div className="pj-head">
          <Crumbs shown={shown} board={board} section="Changes" />
          <h1>Board cannot list the changes of {shown.project.name} yet</h1>
        </div>
        <GapCard
          title="Changes"
          what="changes"
          code={codeOf(shown.changes) ?? ""}
          onRetry={refetch}
        />
      </>
    );
  }
  const open = changes.filter((change) => change.phase !== "done");
  const known = new Set(repos.map((repo) => repo.path));
  const strays = [...new Set(changes.map((change) => change.repository))]
    .filter((path) => !known.has(path))
    .map((path): Repository => ({ path, remote: remoteOf(path), mounts: [], open_changes: null }));
  return (
    <>
      <div className="pj-head">
        <Crumbs shown={shown} board={board} section="Changes" />
        <h1>{changesHeadline(changes)}</h1>
      </div>
      <div className="pj-phases">
        {phases.map((phase) => {
          const inPhase = open.filter((change) => change.phase === phase);
          return (
            <div key={phase} className="pj-ph">
              <span className="pj-cap">{`${phase.charAt(0).toUpperCase()}${phase.slice(1)}`}</span>
              <b>{inPhase.length}</b>
              <span className="pj-cap">{phaseCaption(phase, inPhase)}</span>
            </div>
          );
        })}
      </div>
      {[...repos, ...strays].map((repo) => (
        <RepositoryChanges
          key={repo.path}
          repo={repo}
          changes={changes.filter((change) => change.repository === repo.path)}
          now={now}
        />
      ))}
      {repos.length === 0 && strays.length === 0 && (
        <div className="pj-cap">{counted(0, "repository", "repositories")} in this project.</div>
      )}
      <div className="pj-cap pj-foot">
        Rows come from the <span className="pj-mono">changes</span> section of{" "}
        <span className="pj-mono">projects.show</span>, which lists the changes whose{" "}
        <span className="pj-mono">project</span> field names this project (projects plugin PR 3).
        Waits on is the first missing check from <span className="pj-mono">changes next</span>.
      </div>
    </>
  );
}
