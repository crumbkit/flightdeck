import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";

// BASE-7 gives each effect one owner. Biome refuses the bare globals of
// each effect outside its owner, but a biome-ignore comment turns that off
// for one line, and a global reached through `window` passes it. So this
// test reads the text of every file under src/, this one aside, and fails
// when a file other than an effect's owner holds that effect's call text.
// It reads text, so it does not see a call reached by another spelling,
// such as a renamed global.

/** The directory that holds the page's source. */
const source = import.meta.dirname;

/** This file, which names every pattern below. */
const self = "owners.test.ts";

/** Each effect with its owner, relative to `source`, and its call text. */
const effects = [
  { effect: "fetch", owner: "api/client.ts", call: /\bfetch\s*\(/ },
  {
    effect: "storage writes",
    owner: "storage.ts",
    call: /\b(localStorage|sessionStorage)\s*\.\s*(setItem|removeItem|clear)\s*\(/,
  },
  {
    effect: "the clock and its timers",
    owner: "clock.ts",
    call: /\b(Date\.now|performance\.now|setInterval|setTimeout|requestAnimationFrame)\s*\(/,
  },
  { effect: "clipboard writes", owner: "lib/clipboard.ts", call: /\bclipboard\s*\??\.\s*write/ },
];

/** Returns the path of every file under `directory`, relative to `source`. */
function files(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? files(path) : [relative(source, path)];
  });
}

describe("each effect's owner (BASE-7)", () => {
  const texts = files(source)
    .filter((path) => path !== self)
    .map((path) => ({ path, text: readFileSync(join(source, path), "utf8") }));

  it.each(effects)("is the only file under src/ that holds $effect", ({ owner, call }) => {
    const callers = texts
      .filter(({ path, text }) => path !== owner && call.test(text))
      .map(({ path }) => path);

    expect(callers).toEqual([]);
  });

  it("reads files from every part of src/", () => {
    expect(texts.map(({ path }) => path)).toEqual(
      expect.arrayContaining(["api/client.ts", "clock.ts", "components/CopyButton.tsx"]),
    );
  });
});
