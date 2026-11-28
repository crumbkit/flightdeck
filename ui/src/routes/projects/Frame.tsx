import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useRef } from "react";
import { ApiError } from "@/api/client";
import { describeFailure, isSignedOut } from "@/api/failure";
import { codeOf, itemsOf, type ProjectShow, projectQuery, type Section } from "@/api/projects";
import { useNow } from "@/clock";
import { hrefOf } from "@/lib/place";
import { ago, nameOf } from "./words";

/** Returns Board's code inside a failure of the projects routes, or null. */
export function boardCodeOf(error: unknown): string | null {
  if (!(error instanceof ApiError) || error.failure.kind !== "status") {
    return null;
  }
  const problem = error.failure.problem;
  const code = problem?.fields?.board_code;
  return typeof code === "string" ? code : (problem?.code ?? null);
}

/** Returns whether `error` says that the Board that runs has no projects plugin. */
function noPlugin(error: unknown): boolean {
  return (
    error instanceof ApiError &&
    error.failure.kind === "status" &&
    error.failure.problem?.code === "flightdeck::projects::no_plugin"
  );
}

/**
 * What a page says when its Board call failed: that this Board has no
 * projects plugin, with Board's code, or the failure itself, with the time
 * of the last good reply when the page still shows it.
 */
export function CallFailure({
  error,
  shown,
  at,
  onRetry,
}: {
  error: unknown;
  shown: boolean;
  at: number;
  onRetry: () => void;
}) {
  const now = useNow(10_000, true);
  if (noPlugin(error)) {
    return (
      <div role="alert" className="pj-card">
        <div className="pj-lab">Projects · not available</div>
        <div className="pj-lede">
          This Board has no projects plugin, so it lists no projects. Upgrade Board to a release
          that has the projects plugin.
        </div>
        <span className="pj-code">{boardCodeOf(error)}</span>
      </div>
    );
  }
  return (
    <div role="alert" className="pj-row">
      <span className="pj-result pj-result-bad">
        {describeFailure(error)}
        {shown &&
          ` The page shows the last good reply, from ${ago(new Date(at).toISOString(), now)}.`}
      </span>
      <button type="button" className="pj-ghost" onClick={onRetry}>
        Try again
      </button>
    </div>
  );
}

/**
 * Keeps the last good items of each section of a project's replies in the
 * page's memory, with the time of the reply, so a section that one poll
 * cannot read still shows what the last poll that read it said.
 */
export function useLastGood<T>(
  section: Section<T> | undefined,
  at: number,
): { items: T[]; at: number } | null {
  const last = useRef<{ items: T[]; at: number } | null>(null);
  const items = section === undefined ? null : itemsOf(section);
  if (items !== null) {
    last.current = { items, at };
  }
  return section !== undefined && codeOf(section) !== null ? last.current : null;
}

type FrameProps = {
  name: string;
  board: string | null;
  /** Called when the server refuses the page's token. */
  onSignedOut: () => void;
  /** The page, drawn from the reply and the time it arrived. */
  children: (shown: ProjectShow, at: number, refetch: () => void) => ReactNode;
};

/**
 * One project's pages: asks Board for the project, draws the page from the
 * reply, and keeps the last good reply when a poll fails, marked with its
 * time.
 */
export function Frame({ name, board, onSignedOut, children }: FrameProps) {
  const shown = useQuery(projectQuery(name, board));
  const refused = isSignedOut(shown.error);
  useEffect(() => {
    if (refused) {
      onSignedOut();
    }
  }, [refused, onSignedOut]);
  const refetch = () => void shown.refetch();
  const data = shown.data;
  return (
    <div className="pj">
      {shown.isPending && (
        <p aria-busy="true" className="pj-cap m-0">
          Asking Board for {name}…
        </p>
      )}
      {shown.error !== null && !refused && (
        <CallFailure
          error={shown.error}
          shown={data !== undefined}
          at={shown.dataUpdatedAt}
          onRetry={refetch}
        />
      )}
      {data !== undefined && children(data, shown.dataUpdatedAt, refetch)}
    </div>
  );
}

/** The breadcrumb of a section page: Projects / the project / the section. */
export function Crumbs({
  shown,
  board,
  section,
}: {
  shown: ProjectShow;
  board: string | null;
  section?: string;
}) {
  const list = hrefOf({ view: "projects", board: null, status: null });
  const realm = shown.project.ancestors[0];
  return (
    <nav aria-label="Breadcrumb" className="pj-sub">
      <a href={list}>Projects</a>
      {" / "}
      {section === undefined ? (
        <>
          <a href={list}>{realm?.name ?? nameOf(shown.project.realm)}</a>
          {" / "}
          <span className="pj-mono">{shown.project.name}</span>
        </>
      ) : (
        <>
          <a
            href={hrefOf({
              view: "project",
              name: shown.project.name,
              board,
              page: "show",
              selected: null,
            })}
          >
            {shown.project.name}
          </a>
          {` / ${section}`}
        </>
      )}
    </nav>
  );
}
