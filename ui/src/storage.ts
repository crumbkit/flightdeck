import { z } from "@/lib/zod";

// The storage owner: the one module that reads or writes the browser's
// storage. The page keeps two values: the session's token in session storage,
// which the browser drops when the tab closes, and the theme choice in local
// storage. A browser that refuses storage keeps each value in memory until
// the page reloads.

type Area = "local" | "session";

type Stored<T> = {
  read: () => T | undefined;
  write: (value: T) => boolean;
  remove: () => void;
};

const memory: Record<Area, Map<string, string>> = { local: new Map(), session: new Map() };

function areaStorage(area: Area): Storage {
  const found: Storage | undefined = area === "local" ? localStorage : sessionStorage;
  if (found === undefined) {
    throw new TypeError(`this page has no ${area} storage`);
  }
  return found;
}

function store<T>(key: string, schema: z.ZodType<T>, area: Area): Stored<T> {
  const decode = (text: string): T | undefined => {
    try {
      const parsed = schema.safeParse(JSON.parse(text));
      if (parsed.success) {
        return parsed.data;
      }
    } catch {
      // The text is not JSON, so it is read as bare text below.
    }
    const bare = schema.safeParse(text);
    return bare.success ? bare.data : undefined;
  };

  return {
    read: () => {
      let text = memory[area].get(key) ?? null;
      if (text === null) {
        try {
          text = areaStorage(area).getItem(key);
        } catch {
          text = null;
        }
      }
      return text === null ? undefined : decode(text);
    },
    write: (value) => {
      const text = JSON.stringify(value);
      try {
        areaStorage(area).setItem(key, text);
        memory[area].delete(key);
        return true;
      } catch {
        memory[area].set(key, text);
        return false;
      }
    },
    remove: () => {
      memory[area].delete(key);
      try {
        areaStorage(area).removeItem(key);
      } catch {
        // Nothing was kept.
      }
    },
  };
}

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
