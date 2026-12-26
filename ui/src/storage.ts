import { store } from "@crumbkit/web/storage";
import { z } from "@crumbkit/web/zod";

// The page keeps two values in the browser: the session's token in session
// storage, which the browser drops when the tab closes, and the theme choice
// in local storage. @crumbkit/web/storage is the storage owner (BASE-7);
// this module names the page's two keys and their schemas, and nothing else
// touches storage. A browser that refuses storage, as some private windows
// and a Flare share's frame do, keeps each value only until the page reloads.

/** The person's choice of appearance. */
export const Theme = z.enum(["system", "light", "dark"]);
export type Theme = z.infer<typeof Theme>;

const token = store("flightdeck.token", z.string(), "session");
const theme = store("flightdeck.theme", Theme, "local");

/** Returns the session's token, or null when the page holds none. */
export function readToken(): string | null {
  return token.read() ?? null;
}

/** Keeps the session's token for this tab. */
export function writeToken(value: string): void {
  token.write(value);
}

/** Forgets the session's token, as when the server refuses it. */
export function forgetToken(): void {
  token.remove();
}

/** Returns the stored theme choice, or "system" when there is none. */
export function readTheme(): Theme {
  return theme.read() ?? "system";
}

/** Stores the theme choice. */
export function writeTheme(value: Theme): void {
  theme.write(value);
}
