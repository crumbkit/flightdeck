import { afterEach, describe, expect, it, vi } from "vitest";
import * as storage from "./storage";

/** A stand-in for one of the browser's storage areas, holding `entries`. */
function area(entries: Record<string, string> = {}): Storage {
  const kept = new Map(Object.entries(entries));
  return {
    get length() {
      return kept.size;
    },
    key: (index) => [...kept.keys()][index] ?? null,
    getItem: (key) => kept.get(key) ?? null,
    setItem: (key, value) => {
      kept.set(key, value);
    },
    removeItem: (key) => {
      kept.delete(key);
    },
    clear: () => {
      kept.clear();
    },
  };
}

/** A storage area that refuses every call, as some private windows do. */
function refusing(): Storage {
  const refuse = (): never => {
    throw new DOMException("refused", "SecurityError");
  };
  return {
    length: 0,
    key: refuse,
    getItem: refuse,
    setItem: refuse,
    removeItem: refuse,
    clear: refuse,
  };
}

// @crumbkit/web/storage keeps a refused write in memory until the page
// reloads, and a write the browser keeps clears it, so each case ends with
// one such write of each value.
afterEach(() => {
  vi.stubGlobal("sessionStorage", area());
  vi.stubGlobal("localStorage", area());
  storage.writeToken("cleared");
  storage.writeTheme("system");
  vi.unstubAllGlobals();
});

describe("the session's token", () => {
  it("is kept for the tab only, and forgotten on request", () => {
    const session = area();
    const local = area();
    vi.stubGlobal("sessionStorage", session);
    vi.stubGlobal("localStorage", local);

    storage.writeToken("token-for-test");

    expect(storage.readToken()).toBe("token-for-test");
    expect(session.getItem("flightdeck.token")).toContain("token-for-test");
    expect(local.length).toBe(0);

    storage.forgetToken();

    expect(storage.readToken()).toBeNull();
    expect(session.getItem("flightdeck.token")).toBeNull();
  });

  it("reads a token that an earlier page kept as bare text", () => {
    vi.stubGlobal("sessionStorage", area({ "flightdeck.token": "token-from-before" }));

    expect(storage.readToken()).toBe("token-from-before");
  });

  it("is absent when the page holds none", () => {
    vi.stubGlobal("sessionStorage", area());

    expect(storage.readToken()).toBeNull();
  });

  it("lasts only in memory, and is forgotten on request, when the browser refuses storage", () => {
    vi.stubGlobal("sessionStorage", refusing());

    expect(storage.readToken()).toBeNull();
    expect(() => storage.writeToken("token-for-test")).not.toThrow();
    expect(storage.readToken()).toBe("token-for-test");
    expect(() => storage.forgetToken()).not.toThrow();
    expect(storage.readToken()).toBeNull();
  });
});

describe("the theme choice", () => {
  it("lasts across visits in local storage", () => {
    const local = area();
    vi.stubGlobal("localStorage", local);

    storage.writeTheme("dark");

    expect(storage.readTheme()).toBe("dark");
    expect(local.getItem("flightdeck.theme")).toContain("dark");
  });

  it("reads a choice that an earlier page kept as bare text", () => {
    vi.stubGlobal("localStorage", area({ "flightdeck.theme": "light" }));

    expect(storage.readTheme()).toBe("light");
  });

  it("is the system's when none is kept or the kept one is unknown", () => {
    vi.stubGlobal("localStorage", area());
    expect(storage.readTheme()).toBe("system");

    vi.stubGlobal("localStorage", area({ "flightdeck.theme": "solarised" }));
    expect(storage.readTheme()).toBe("system");
  });

  it("lasts only in memory when the browser refuses storage", () => {
    vi.stubGlobal("localStorage", refusing());

    expect(storage.readTheme()).toBe("system");
    expect(() => storage.writeTheme("dark")).not.toThrow();
    expect(storage.readTheme()).toBe("dark");
  });
});
