import { afterEach, describe, expect, it, vi } from "vitest";
import { forgetToken, readTheme, readToken, writeTheme, writeToken } from "./storage";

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

afterEach(() => {
  forgetToken();
  vi.unstubAllGlobals();
});

describe("the session's token", () => {
  it("is kept for the tab only, and forgotten on request", () => {
    const session = area();
    const local = area();
    vi.stubGlobal("sessionStorage", session);
    vi.stubGlobal("localStorage", local);

    writeToken("token-for-test");

    expect(readToken()).toBe("token-for-test");
    expect(session.getItem("flightdeck.token")).toContain("token-for-test");
    expect(local.length).toBe(0);

    forgetToken();

    expect(readToken()).toBeNull();
    expect(session.getItem("flightdeck.token")).toBeNull();
  });

  it("reads a token that an earlier page kept as bare text", () => {
    vi.stubGlobal("sessionStorage", area({ "flightdeck.token": "token-from-before" }));

    expect(readToken()).toBe("token-from-before");
  });

  it("is absent when the page holds none", () => {
    vi.stubGlobal("sessionStorage", area());

    expect(readToken()).toBeNull();
  });

  it("is absent, and its write throws nothing, when the browser refuses storage", () => {
    vi.stubGlobal("sessionStorage", refusing());

    expect(readToken()).toBeNull();
    expect(() => writeToken("token-for-test")).not.toThrow();
    expect(() => forgetToken()).not.toThrow();
  });
});

describe("the theme choice", () => {
  it("lasts across visits in local storage", () => {
    const local = area();
    vi.stubGlobal("localStorage", local);

    writeTheme("dark");

    expect(readTheme()).toBe("dark");
    expect(local.getItem("flightdeck.theme")).toContain("dark");
  });

  it("reads a choice that an earlier page kept as bare text", () => {
    vi.stubGlobal("localStorage", area({ "flightdeck.theme": "light" }));

    expect(readTheme()).toBe("light");
  });

  it("is the system's when none is kept or the kept one is unknown", () => {
    vi.stubGlobal("localStorage", area());
    expect(readTheme()).toBe("system");

    vi.stubGlobal("localStorage", area({ "flightdeck.theme": "sepia" }));
    expect(readTheme()).toBe("system");
  });

  it("is the system's, and its write throws nothing, when the browser refuses storage", () => {
    vi.stubGlobal("localStorage", refusing());

    expect(readTheme()).toBe("system");
    expect(() => writeTheme("dark")).not.toThrow();
  });
});
