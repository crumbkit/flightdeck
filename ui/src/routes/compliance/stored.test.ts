import { act, renderHook } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { sampleDocument } from "../../../tests/fixtures/compliance/sample.ts";
import { KEPT, NOT_KEPT, useStoredView, viewAddress } from "./stored.ts";

/** The stored view's key for the sample's imposed set. */
const KEY = "flightdeck.compliance.view.platform-standard";

/** Stores `removed` and `hidden` as the reader's view, as an earlier visit would. */
function store(removed: readonly string[], hidden: readonly string[] = []) {
  window.localStorage.setItem(KEY, JSON.stringify({ v: 1, removed, hidden }));
}

/** Returns the stored view, or null when none is stored. */
function stored(): unknown {
  const text = window.localStorage.getItem(KEY);
  return text === null ? null : JSON.parse(text);
}

/**
 * Renders the hook on the sample at the page query `initial`, with an
 * address that records each move and then holds the query it moved to.
 */
function render(initial = "") {
  const moves: Array<{ search: string; replace: boolean }> = [];
  const hook = renderHook(() => {
    const [search, setSearch] = useState(initial);
    const navigate = (next: string, options?: { readonly replace?: boolean }) => {
      moves.push({ search: next, replace: options?.replace === true });
      setSearch(next);
    };
    return useStoredView(sampleDocument(), { search, navigate });
  });
  return { hook, moves };
}

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("the stored view's note before the reader changes anything", () => {
  it("a_refusing_browser_reads_not_kept_from_the_start", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "SecurityError");
    });
    const { hook } = render();
    expect(hook.result.current.keptNote).toBe(NOT_KEPT);
  });

  it("an_allowing_browser_reads_kept_from_the_start", () => {
    const { hook } = render();
    expect(hook.result.current.keptNote).toBe(KEPT);
  });
});

describe("the view in the page's address", () => {
  it("a view in the address wins over the stored view, which then holds the address's view", () => {
    store(["web-portal"], ["suites"]);
    const { hook } = render("?removed=payments-api");
    expect(hook.result.current.removed).toEqual(["payments-api"]);
    expect(hook.result.current.hidden).toEqual([]);
    expect(stored()).toEqual({ v: 1, removed: ["payments-api"], hidden: [] });
  });

  it("a reload that finds no stored view keeps the view the address holds", () => {
    const { hook } = render("?removed=payments-api&hidden=suites,written");
    expect(hook.result.current.removed).toEqual(["payments-api"]);
    expect(hook.result.current.hidden).toEqual(["suites", "written"]);
  });

  it("with no view in the address the stored view applies and replaces the address's history entry", () => {
    store(["web-portal"], ["suites"]);
    const { hook, moves } = render();
    expect(hook.result.current.removed).toEqual(["web-portal"]);
    expect(moves).toEqual([{ search: "?removed=web-portal&hidden=suites", replace: true }]);
  });

  it("a whole view leaves the address alone", () => {
    const { moves } = render();
    expect(moves).toEqual([]);
  });

  it("removing a repository writes the view to the address as a new history entry and to storage", () => {
    const { hook, moves } = render();
    act(() => hook.result.current.remove("payments-api"));
    expect(moves).toEqual([{ search: "?removed=payments-api", replace: false }]);
    expect(hook.result.current.removed).toEqual(["payments-api"]);
    expect(stored()).toEqual({ v: 1, removed: ["payments-api"], hidden: [] });
  });

  it("adding back the last removed repository takes the view out of the address and stores the whole page", () => {
    const { hook, moves } = render("?removed=payments-api");
    act(() => hook.result.current.add("payments-api"));
    expect(moves.at(-1)).toEqual({ search: "", replace: false });
    expect(hook.result.current.removed).toEqual([]);
    expect(stored()).toBeNull();
  });

  it("reset takes the view out of the address and forgets the stored view", () => {
    const { hook, moves } = render("?removed=payments-api&hidden=suites");
    act(() => hook.result.current.reset());
    expect(moves.at(-1)).toEqual({ search: "", replace: false });
    expect(hook.result.current.removed).toEqual([]);
    expect(hook.result.current.hidden).toEqual([]);
    expect(stored()).toBeNull();
  });

  it("a refusing browser still keeps the view in the address and says it is not kept", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "SecurityError");
    });
    const { hook, moves } = render();
    act(() => hook.result.current.remove("payments-api"));
    expect(moves).toEqual([{ search: "?removed=payments-api", replace: false }]);
    expect(hook.result.current.removed).toEqual(["payments-api"]);
    expect(hook.result.current.keptNote).toBe(NOT_KEPT);
  });

  it.each([
    ["an encoding that does not decode", "?removed=%E0%A4%A"],
    ["a category the page does not know", "?hidden=bogus"],
    ["one unknown category among known ones", "?hidden=suites,bogus"],
    ["a key given twice", "?removed=payments-api&removed=web-portal"],
    ["an empty name", "?removed=payments-api,"],
  ])("an address view with %s is ignored and the stored view applies", (_, search) => {
    store(["web-portal"]);
    const { hook } = render(search);
    expect(hook.result.current.removed).toEqual(["web-portal"]);
    expect(hook.result.current.hidden).toEqual([]);
  });

  it("a well-formed address view with the same keys applies", () => {
    store(["web-portal"]);
    const { hook } = render("?removed=payments-api,mobile-app&hidden=suites");
    expect(hook.result.current.removed).toEqual(["payments-api", "mobile-app"]);
    expect(hook.result.current.hidden).toEqual(["suites"]);
  });

  it("a name the config does not list is dropped from the address's view", () => {
    store(["web-portal"]);
    const { hook } = render("?removed=gone%2Frepo,payments-api");
    expect(hook.result.current.removed).toEqual(["payments-api"]);
  });
});

describe("the view's address", () => {
  it("writes a whole view as no query", () => {
    expect(viewAddress.format({ removed: [], hidden: [] })).toBe("");
  });

  it("round-trips a name that holds a comma, a percent sign or a slash", () => {
    const view = { removed: ["owner/a,b", "owner/50%"], hidden: ["written" as const] };
    const search = viewAddress.format(view);
    expect(viewAddress.parse(search)).toEqual(view);
  });

  it("reads a query with no view as no view", () => {
    expect(viewAddress.parse("?tile=failing&rows=all")).toBeNull();
  });
});
