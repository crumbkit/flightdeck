import { describe, expect, it } from "vitest";
import { hrefOf, placeOf } from "./place";

describe("placeOf", () => {
  it("reads no fragment, or one of another form, as the start", () => {
    expect(placeOf("")).toEqual({ view: "start" });
    expect(placeOf("#/")).toEqual({ view: "start" });
    expect(placeOf("#/elsewhere")).toEqual({ view: "start" });
  });

  it("reads the workspaces list and one workspace by its name", () => {
    expect(placeOf("#/workspaces")).toEqual({ view: "workspaces" });
    expect(placeOf("#/workspaces/reading-list")).toEqual({
      view: "workspace",
      name: "reading-list",
    });
  });

  it("decodes an escaped name and reads an empty one as the list", () => {
    expect(placeOf("#/workspaces/a%20b")).toEqual({ view: "workspace", name: "a b" });
    expect(placeOf("#/workspaces/")).toEqual({ view: "workspaces" });
    expect(placeOf("#/workspaces/%E0%A4%A")).toEqual({ view: "workspaces" });
  });
});

describe("placeOf for the Workflows page", () => {
  it("reads the page, one graph by its slug, and what is selected", () => {
    expect(placeOf("#/workflows")).toEqual({ view: "workflows", slug: null, selected: null });
    expect(placeOf("#/workflows/development-flow")).toEqual({
      view: "workflows",
      slug: "development-flow",
      selected: null,
    });
    expect(placeOf("#/workflows/development-flow?selected=%2Fchanges%2Fa-b")).toEqual({
      view: "workflows",
      slug: "development-flow",
      selected: "/changes/a-b",
    });
  });

  it("reads a slug that is not lowercase words joined by hyphens as no slug", () => {
    expect(placeOf("#/workflows/Development")).toEqual({
      view: "workflows",
      slug: null,
      selected: null,
    });
    expect(placeOf("#/workflows/a--b?selected=")).toEqual({
      view: "workflows",
      slug: null,
      selected: null,
    });
    expect(placeOf("#/workflowsx")).toEqual({ view: "start" });
  });
});

describe("hrefOf", () => {
  it("writes each place as the fragment that placeOf reads back", () => {
    for (const place of [
      { view: "start" } as const,
      { view: "workspaces" } as const,
      { view: "workspace", name: "a b/c" } as const,
      { view: "workflows", slug: null, selected: null } as const,
      { view: "workflows", slug: "small-flow", selected: null } as const,
      { view: "workflows", slug: "small-flow", selected: "/changes/a b&c" } as const,
    ]) {
      expect(placeOf(hrefOf(place))).toEqual(place);
    }
  });
});

describe("placeOf for the project pages", () => {
  it("reads the Projects page with the filters its address keeps", () => {
    expect(placeOf("#/projects")).toEqual({ view: "projects", board: null, status: null });
    expect(placeOf("#/projects?board=%2Fteam&status=paused")).toEqual({
      view: "projects",
      board: "/team",
      status: "paused",
    });
  });

  it("reads one project, its section pages and what is selected", () => {
    expect(placeOf("#/projects/board")).toEqual({
      view: "project",
      name: "board",
      board: null,
      page: "show",
      selected: null,
    });
    expect(
      placeOf("#/projects/weekly-list/tasks?board=%2Fteam&selected=%2Fteam%2Ftasks%2Fx.md"),
    ).toEqual({
      view: "project",
      name: "weekly-list",
      board: "/team",
      page: "tasks",
      selected: "/team/tasks/x.md",
    });
    expect(placeOf("#/projects/board/elsewhere")).toEqual(placeOf("#/projects/board"));
    expect(placeOf("#/projects/Board")).toEqual({ view: "projects", board: null, status: null });
  });

  it("opens the project's page at the address of the Changes page it once had", () => {
    expect(placeOf("#/projects/weekly-list/changes?board=%2Fteam")).toEqual({
      view: "project",
      name: "weekly-list",
      board: "/team",
      page: "show",
      selected: null,
    });
  });

  it("writes each place back to the fragment it reads", () => {
    for (const hash of [
      "#/projects",
      "#/projects?board=%2Fteam&status=done",
      "#/projects/board",
      "#/projects/board/questions?selected=%2Fprojects%2Fboard%2Fquestions%2Fq",
      "#/projects/weekly-list/tasks?board=%2Fteam",
    ]) {
      expect(hrefOf(placeOf(hash))).toBe(hash);
    }
  });
});

describe("placeOf for the Journeys page", () => {
  it("reads the page and the selected journey's path, and writes them back", () => {
    expect(placeOf("#/journeys")).toEqual({ view: "journeys", selected: null });
    const selected = { view: "journeys", selected: "/journeys/shelf/a-b.md" } as const;
    expect(placeOf("#/journeys?selected=%2Fjourneys%2Fshelf%2Fa-b.md")).toEqual(selected);
    expect(placeOf(hrefOf(selected))).toEqual(selected);
    expect(hrefOf({ view: "journeys", selected: null })).toBe("#/journeys");
  });
});
