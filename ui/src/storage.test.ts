import { afterEach, describe, expect, it, vi } from "vitest";
import { canKeepView, clearView, readView, writeView } from "./storage.ts";

const SET = "platform-controls";
const KEY = "flightdeck.compliance.view.platform-controls";
const NAMES = ["owner/app", "owner/api", "owner/ci"];

afterEach(() => {
  // biome-ignore lint/style/noRestrictedGlobals: the test reads what the storage owner wrote
  localStorage.clear();
});

/** Writes `value` under the view's key, as an earlier visit would have. */
function stored(value: string): void {
  // biome-ignore lint/style/noRestrictedGlobals: the test sets up what the storage owner reads
  localStorage.setItem(KEY, value);
}

/** Returns what the view's key holds. */
function held(): unknown {
  // biome-ignore lint/style/noRestrictedGlobals: the test reads what the storage owner wrote
  const text = localStorage.getItem(KEY);
  return text === null ? null : JSON.parse(text);
}

describe("the Compliance page's stored view", () => {
  it("an_invalid_stored_view_is_ignored", () => {
    stored(JSON.stringify({ v: 2, removed: ["owner/app"], hidden: [] }));
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
    stored("not json");
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
    stored(JSON.stringify({ v: 1, removed: ["owner/app"], hidden: ["groups"] }));
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
  });

  it("a_valid_stored_view_restores", () => {
    stored(JSON.stringify({ v: 1, removed: ["owner/app"], hidden: ["suites"] }));
    expect(readView(SET)).toEqual({ removed: ["owner/app"], hidden: ["suites"] });
  });

  it("a_refused_store_keeps_the_view_for_the_visit", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "SecurityError");
    });
    expect(writeView(SET, { removed: ["owner/app"], hidden: [] }, NAMES)).toBe(false);
  });

  it("an_allowing_store_keeps_it", () => {
    expect(writeView(SET, { removed: ["owner/app"], hidden: ["written"] }, NAMES)).toBe(true);
    expect(held()).toEqual({ v: 1, removed: ["owner/app"], hidden: ["written"] });
    expect(readView(SET)).toEqual({ removed: ["owner/app"], hidden: ["written"] });
  });

  it("a_removed_repository_the_config_dropped_is_pruned", () => {
    writeView(SET, { removed: ["owner/app", "owner/gone"], hidden: [] }, NAMES);
    expect(held()).toEqual({ v: 1, removed: ["owner/app"], hidden: [] });
  });

  it("one_it_still_lists_stays_removed", () => {
    writeView(SET, { removed: ["owner/ci"], hidden: [] }, NAMES);
    expect(readView(SET).removed).toEqual(["owner/ci"]);
  });

  it("reset_clears_the_stored_view", () => {
    writeView(SET, { removed: ["owner/ci"], hidden: ["trial"] }, NAMES);
    clearView(SET);
    expect(held()).toBeNull();
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
  });

  it("keeps one view for each imposed set", () => {
    writeView(SET, { removed: ["owner/ci"], hidden: [] }, NAMES);
    expect(readView("other-set")).toEqual({ removed: [], hidden: [] });
  });
});

describe("whether the browser keeps a view", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("a_refusing_store_says_it_cannot_keep_a_view", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "SecurityError");
    });
    expect(canKeepView()).toBe(false);
  });

  it("an_allowing_store_says_it_can_and_keeps_no_probe", () => {
    expect(canKeepView()).toBe(true);
    // biome-ignore lint/style/noRestrictedGlobals: the test reads what the storage owner left
    expect(localStorage.length).toBe(0);
  });
});
