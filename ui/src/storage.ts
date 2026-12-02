import { CATEGORIES } from "@crumbkit/flightdeck-headless/shown";
import { z } from "@/api/zod";

// The storage owner (BASE-7). The page keeps three values in the browser:
// the session's token in sessionStorage, which the browser drops when the
// tab closes, the theme choice in localStorage, and the Compliance page's
// view, the repositories and categories its reader took off it, in
// localStorage under one key per imposed set. Nothing else reads or writes
// storage. A browser that refuses storage, as some private windows and a
// Flare share's frame do, gives no token, the system theme and the whole
// page, and a view lasts only for the visit.

const tokenKey = "flightdeck.token";
const themeKey = "flightdeck.theme";

/** The person's choice of appearance. */
export const Theme = z.enum(["system", "light", "dark"]);
export type Theme = z.infer<typeof Theme>;

/** Returns the session's token, or null when the page holds none. */
export function readToken(): string | null {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    return sessionStorage.getItem(tokenKey);
  } catch {
    return null;
  }
}

/** Keeps the session's token for this tab. */
export function writeToken(token: string): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    sessionStorage.setItem(tokenKey, token);
  } catch {
    // A tab that refuses storage keeps the token only until it reloads.
  }
}

/** Forgets the session's token, as when the server refuses it. */
export function forgetToken(): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    sessionStorage.removeItem(tokenKey);
  } catch {
    // Nothing was stored.
  }
}

/** Returns the stored theme choice, or "system" when there is none. */
export function readTheme(): Theme {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    const parsed = Theme.safeParse(localStorage.getItem(themeKey));
    return parsed.success ? parsed.data : "system";
  } catch {
    return "system";
  }
}

/** Stores the theme choice. */
export function writeTheme(theme: Theme): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(themeKey, theme);
  } catch {
    // The choice then lasts until the page reloads.
  }
}

/** The Compliance page's view key for the imposed set `set`. */
function viewKey(set: string): string {
  return `flightdeck.compliance.view.${set}`;
}

/** What the Compliance page stores: the repositories and the categories its reader took off it. */
const StoredView = z.object({
  v: z.literal(1),
  removed: z.array(z.string()),
  hidden: z.array(z.enum(CATEGORIES)),
});

/** The Compliance page's view: the repositories and the categories its reader took off it. */
export type ComplianceView = Omit<z.infer<typeof StoredView>, "v">;

/** The view of a page its reader has not changed. */
const WHOLE: ComplianceView = { removed: [], hidden: [] };

/** Returns the stored view of the imposed set `set`, or the whole page when none is stored, it fails its schema or storage is refused. */
export function readView(set: string): ComplianceView {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    const text = localStorage.getItem(viewKey(set));
    if (text === null) return WHOLE;
    const parsed = StoredView.safeParse(JSON.parse(text));
    return parsed.success ? { removed: parsed.data.removed, hidden: parsed.data.hidden } : WHOLE;
  } catch {
    return WHOLE;
  }
}

/**
 * Stores `view` for the imposed set `set`, leaving out each removed
 * repository that `names`, the config's repositories, no longer lists.
 * Returns whether the browser kept it; when it refuses, the page keeps the
 * view for the visit.
 */
export function writeView(set: string, view: ComplianceView, names: readonly string[]): boolean {
  const removed = view.removed.filter((name) => names.includes(name));
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(viewKey(set), JSON.stringify({ v: 1, removed, hidden: view.hidden }));
    return true;
  } catch {
    return false;
  }
}

/** The key the storage owner writes and removes at once to learn whether the browser keeps a value. */
const probeKey = "flightdeck.compliance.probe";

/** Returns whether the browser keeps a Compliance view, by writing and removing a probe value. */
export function canKeepView(): boolean {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(probeKey, "1");
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.removeItem(probeKey);
    return true;
  } catch {
    return false;
  }
}

/** Forgets the stored view of the imposed set `set`, as Reset does. */
export function clearView(set: string): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.removeItem(viewKey(set));
  } catch {
    // Nothing was stored.
  }
}
