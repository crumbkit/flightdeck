import { useSyncExternalStore } from "react";

/** The pages of one project: the project itself and a page per section. */
export const projectPages = ["show", "tasks", "questions"] as const;
export type ProjectPage = (typeof projectPages)[number];

/**
 * Where the page is: the start, which is the tool's page when flightdeck
 * holds a tool and the workspaces list otherwise, the workspaces list, one
 * workspace, the Projects page, one project's pages, or the Workflows page.
 * The Projects page keeps its Board and Status filters, and a project's
 * pages name the nested board that holds the project, `null` for the board
 * itself, and what is selected: a task's or a question's path. The
 * Workflows page names a graph by
 * its slug, or the first graph when it names none, and may name what is
 * selected: a node's id, a group's id or a change's path, the last for a
 * change page's link. The Journeys page may name the selected journey's
 * path, and a journey run's page names the journey and the run's steps
 * record in its evidence. The address's fragment holds it, so the browser's
 * back button and a link work.
 */
export type Place =
  | { view: "start" }
  | { view: "workspaces" }
  | { view: "workspace"; name: string }
  | { view: "workflows"; slug: string | null; selected: string | null }
  | { view: "journeys"; selected: string | null }
  | { view: "journey-run"; journey: string; evidence: string }
  | { view: "projects"; board: string | null; status: string | null }
  | {
      view: "project";
      name: string;
      board: string | null;
      page: ProjectPage;
      selected: string | null;
    };

const projectsPrefix = "#/projects";

const slug = /^[a-z0-9]+(-[a-z0-9]+)*$/;

/** Returns the value of `key` in `query`, or null when it is absent or empty. */
function param(query: URLSearchParams, key: string): string | null {
  const value = query.get(key);
  return value === null || value === "" ? null : value;
}

/**
 * Returns the place of the fragment's rest after `#/projects`. An address
 * that names a page the project does not have, such as the Changes page of
 * an earlier Flightdeck, opens the project's own page.
 */
function projectsOf(rest: string): Place {
  const [path = "", text = ""] = rest.split("?", 2);
  const query = new URLSearchParams(text);
  const board = param(query, "board");
  const [name = "", page = "show"] = path.replace(/^\//, "").split("/", 2);
  if (name === "" || !slug.test(name)) {
    return { view: "projects", board, status: param(query, "status") };
  }
  const known = projectPages.find((each) => each === page) ?? "show";
  return { view: "project", name, board, page: known, selected: param(query, "selected") };
}

/** Returns `path` with the query of the non-null `values`. */
function withQuery(path: string, values: Record<string, string | null>): string {
  const kept = Object.entries(values).filter(
    (entry): entry is [string, string] => entry[1] !== null,
  );
  return kept.length === 0 ? path : `${path}?${new URLSearchParams(kept).toString()}`;
}

const prefix = "#/workspaces";

const workflowsPrefix = "#/workflows";

/** Returns the Workflows place of the fragment's rest after `#/workflows`. */
function workflowsOf(rest: string): Place {
  const [path = "", query = ""] = rest.split("?", 2);
  const name = path.replace(/^\//, "");
  const selected = new URLSearchParams(query).get("selected");
  return {
    view: "workflows",
    slug: slug.test(name) ? name : null,
    selected: selected === "" ? null : selected,
  };
}

/** Returns the place that the fragment `hash` names. */
export function placeOf(hash: string): Place {
  const run = /^#\/journeys\/run(\?.*)?$/.exec(hash);
  if (run !== null) {
    const query = new URLSearchParams(run[1] ?? "");
    const journey = param(query, "journey");
    const evidence = param(query, "evidence");
    return journey === null || evidence === null
      ? { view: "journeys", selected: journey }
      : { view: "journey-run", journey, evidence };
  }
  const journeys = /^#\/journeys(\?.*)?$/.exec(hash);
  if (journeys !== null) {
    return {
      view: "journeys",
      selected: param(new URLSearchParams(journeys[1] ?? ""), "selected"),
    };
  }
  const projects = /^#\/projects([/?].*)?$/.exec(hash);
  if (projects !== null) {
    return projectsOf(projects[1] ?? "");
  }
  const workflows = /^#\/workflows([/?].*)?$/.exec(hash);
  if (workflows !== null) {
    return workflowsOf(workflows[1] ?? "");
  }
  const match = /^#\/workspaces(\/.*)?$/.exec(hash);
  if (match === null) {
    return { view: "start" };
  }
  try {
    const name = decodeURIComponent(match[1]?.slice(1) ?? "");
    return name === "" ? { view: "workspaces" } : { view: "workspace", name };
  } catch {
    return { view: "workspaces" };
  }
}

/** Returns the fragment of `place`, for a link's `href`. */
export function hrefOf(place: Place): string {
  if (place.view === "projects") {
    return withQuery(projectsPrefix, { board: place.board, status: place.status });
  }
  if (place.view === "project") {
    const page = place.page === "show" ? "" : `/${place.page}`;
    return withQuery(`${projectsPrefix}/${place.name}${page}`, {
      board: place.board,
      selected: place.selected,
    });
  }
  if (place.view === "workflows") {
    const path = place.slug === null ? workflowsPrefix : `${workflowsPrefix}/${place.slug}`;
    return place.selected === null
      ? path
      : `${path}?${new URLSearchParams({ selected: place.selected }).toString()}`;
  }
  if (place.view === "journeys") {
    return withQuery("#/journeys", { selected: place.selected });
  }
  if (place.view === "journey-run") {
    return withQuery("#/journeys/run", { journey: place.journey, evidence: place.evidence });
  }
  if (place.view === "workspace") {
    return `${prefix}/${encodeURIComponent(place.name)}`;
  }
  return place.view === "start" ? "#/" : prefix;
}

function subscribe(changed: () => void): () => void {
  window.addEventListener("hashchange", changed);
  return () => window.removeEventListener("hashchange", changed);
}

/** Returns the place that the address names now, and draws again when it changes. */
export function usePlace(): Place {
  const hash = useSyncExternalStore(subscribe, () => window.location.hash);
  return placeOf(hash);
}

/** Moves the page to `place`, as a link to it does. */
export function go(place: Place): void {
  window.location.hash = hrefOf(place);
}
