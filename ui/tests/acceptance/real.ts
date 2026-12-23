import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { appendFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { test as checked } from "./checks";
import { slowReading } from "./reading";

/** The repository's root, which holds the built flightdeck and shelf. */
const root = path.resolve(import.meta.dirname, "../../..");

/** How long flightdeck may take to print its two lines. */
const startLimitMs = 10_000;

/** A running `flightdeck open [tool] --no-browser`. */
export type Served = {
  /** The opener page, as a file URL. Opening it signs the page in. */
  opener: string;
  /** The tool's data directory, `XDG_DATA_HOME`, which the test may fill. */
  data: string;
  /** Lets slow reading's stream print its next line. */
  release: () => Promise<void>;
};

/**
 * Reads the first two lines that flightdeck prints to standard error. The
 * second line names the opener page: `Open <path> in a browser. ...`.
 */
async function openerOf(child: ChildProcess): Promise<string> {
  if (child.stderr === null) {
    throw new Error("flightdeck's standard error is not piped");
  }
  const lines: string[] = [];
  const reader = createInterface({ input: child.stderr });
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, reject) => {
    // biome-ignore lint/style/noRestrictedGlobals: the test harness times flightdeck's start in Node, outside the page (BASE-7)
    timer = setTimeout(
      () => reject(new Error("flightdeck did not print its opener page in time")),
      startLimitMs,
    );
  });
  try {
    const read = (async () => {
      for await (const line of reader) {
        lines.push(line);
        if (lines.length === 2) {
          return line;
        }
      }
      throw new Error(`flightdeck stopped after printing: ${lines.join(" / ")}`);
    })();
    const second = await Promise.race([read, late]);
    const opener = /^Open (.+) in a browser\./.exec(second)?.[1];
    if (opener === undefined) {
      throw new Error(`flightdeck's second line names no opener page: ${second}`);
    }
    return pathToFileURL(opener).href;
  } finally {
    clearTimeout(timer);
    reader.close();
  }
}

/**
 * The boards that the known boards file names, besides the personal board
 * that flightdeck starts on: each a folder under the test's home, which a
 * `missing` board lacks and an `empty` board holds with no journeys. They
 * sit in an object, because Playwright reads an array option as a fixture.
 */
type KnownBoards = { boards: { name: string; kind?: "missing" | "empty" }[] };

/**
 * Writes `config/board/config.json` under `home`, naming a personal board
 * and each of `known`'s boards, and makes their folders, or writes nothing
 * when `known` names no board.
 */
async function writeKnownBoards(home: string, known: KnownBoards) {
  if (known.boards.length === 0) {
    return;
  }
  const folder = (name: string) => path.join(home, "boards", name);
  await mkdir(folder("personal"), { recursive: true });
  for (const board of known.boards) {
    if (board.kind !== "missing") {
      await mkdir(folder(board.name), { recursive: true });
    }
    if (board.kind === "empty") {
      await writeFile(path.join(folder(board.name), ".no-journeys"), "");
    }
  }
  await mkdir(path.join(home, "config", "board"), { recursive: true });
  await writeFile(
    path.join(home, "config", "board", "config.json"),
    JSON.stringify({
      personal: folder("personal"),
      boards: known.boards.map((board) => folder(board.name)),
    }),
  );
}

/**
 * The checked test, with `served`: flightdeck serving the debug build's
 * page for `tool`, shelf by default, or reading, as
 * scripts/install-test-tools.sh installs them. "slow reading" is reading
 * whose `entries stream` prints each line only when the test calls
 * `release`. "pretty shelf" is tests/fixtures/pretty/shelf, which indents
 * shelf's JSON as a crumbkit tool that sets `JsonLayout::Pretty` does.
 * "environment shelf" is tests/fixtures/environment/shelf, which mounts
 * `self environment list` as crumbkit-starmap does. "no tool" starts
 * flightdeck without a tool, so the page shows the workspaces. Every
 * flightdeck asks tests/fixtures/mxv/mxv, the fake mxv, for the workspaces,
 * and tests/fixtures/board/fake/board, the fake board, for the workflows.
 * Each test starts its own flightdeck, because a launch code
 * works once, and stops it when the test ends. The `page` job builds
 * target/debug/flightdeck and installs the test tools before `acceptance`.
 * `test.use({ readOnly: true })` starts it with
 * `--read-only`. `test.use({ ranBefore: { runs: [["books", "list"]] } })`
 * runs the tool with each argument vector first, in the same directories,
 * so its usage log holds those runs when flightdeck loads it. The runs sit
 * in an object, because Playwright reads an array option as a fixture.
 * `test.use({ knownBoards: { boards: [{ name: "harbour" }] } })` writes a
 * known boards file that names a personal board and those boards, so the
 * Journeys page offers its picker; the fake board reads them all alike.
 * `huge: true` adds a copy of the last run whose wall time and output are
 * too large for the page to hold as numbers, and `heavy: true` adds a copy
 * whose output is 9,000 bytes, so its command's path passes the budget.
 */
export const test = checked.extend<{
  tool: "shelf" | "reading" | "slow reading" | "pretty shelf" | "environment shelf" | "no tool";
  readOnly: boolean;
  ranBefore: { runs: string[][]; huge?: boolean; heavy?: boolean };
  knownBoards: KnownBoards;
  served: Served;
}>({
  tool: ["shelf", { option: true }],
  readOnly: [false, { option: true }],
  ranBefore: [{ runs: [] }, { option: true }],
  knownBoards: [{ boards: [] }, { option: true }],
  served: async ({ tool, readOnly, ranBefore, knownBoards }, use) => {
    const home = await mkdtemp(path.join(tmpdir(), "flightdeck-acceptance-"));
    const data = path.join(home, "data");
    await writeKnownBoards(home, knownBoards);
    const installed = (name: string) => path.join(root, "target/test-tools/bin", name);
    const slow = tool === "slow reading" ? await slowReading(home, installed("reading")) : null;
    const wrappers: Record<string, string> = {
      "pretty shelf": path.join(root, "tests/fixtures/pretty/shelf"),
      "environment shelf": path.join(root, "tests/fixtures/environment/shelf"),
    };
    const program =
      tool === "no tool" ? null : (slow?.program ?? wrappers[tool] ?? installed(tool));
    const env = {
      ...process.env,
      XDG_CONFIG_HOME: path.join(home, "config"),
      XDG_DATA_HOME: data,
      XDG_STATE_HOME: path.join(home, "state"),
      XDG_CACHE_HOME: path.join(home, "cache"),
      FLIGHTDECK_MXV: path.join(root, "tests/fixtures/mxv/mxv"),
      FLIGHTDECK_BOARD_PROGRAM: path.join(root, "tests/fixtures/board/fake/board"),
      FAKE_BOARD_FOLDERS: "check",
    };
    for (const words of ranBefore.runs) {
      if (program !== null) {
        spawnSync(program, words, { env, stdio: "ignore" });
      }
    }
    if (ranBefore.huge === true || ranBefore.heavy === true) {
      const log = path.join(home, "state", tool, "usage.jsonl");
      const last = (await readFile(log, "utf8")).trimEnd().split("\n").at(-1) ?? "";
      const copy =
        ranBefore.huge === true
          ? last
              .replace(/"ms":\d+/, `"ms":9007199254740993`)
              .replace(/"out_bytes":\d+/, `"out_bytes":18446744073709551615`)
          : last.replace(/"out_bytes":\d+/, `"out_bytes":9000`);
      await appendFile(log, `${copy}\n`);
    }
    const child = spawn(
      path.join(root, "target/debug/flightdeck"),
      [
        "open",
        ...(program === null ? [] : [program]),
        "--no-browser",
        ...(readOnly ? ["--read-only"] : []),
      ],
      { env, stdio: ["ignore", "ignore", "pipe"] },
    );
    try {
      const release = async () => {
        if (slow === null) {
          throw new Error(`${tool} has no stream to release`);
        }
        await slow.release();
      };
      await use({ opener: await openerOf(child), data, release });
    } finally {
      await slow?.close();
      if (child.exitCode === null) {
        child.kill("SIGTERM");
        await once(child, "exit");
      }
      await rm(home, { recursive: true, force: true });
    }
  },
});
