import { spawnSync } from "node:child_process";

/**
 * A way to read a command line: the shell, its options, and whether it
 * reads the line from standard input after the lines that turn history
 * expansion on, as an interactive bash has it.
 */
type Reader = { name: string; shell: string; options: string[]; typed: boolean };

/** Each reader, with options that keep the shell from reading a person's configuration. */
const readers: Reader[] = [
  { name: "sh", shell: "sh", options: [], typed: false },
  { name: "bash", shell: "bash", options: ["--noprofile", "--norc"], typed: false },
  {
    name: "bash with history expansion",
    shell: "bash",
    options: ["--noprofile", "--norc"],
    typed: true,
  },
  { name: "zsh", shell: "zsh", options: ["-f"], typed: false },
  { name: "fish", shell: "fish", options: ["--no-config"], typed: false },
];

/** The variable that makes a missing bash, zsh or fish fail the check, as CI sets it. */
const everyShell = "CRUMBKIT_EVERY_SHELL";

/**
 * Returns, for each case that a shell reads as other words, a sentence
 * that names the shell, the line and what it read, so an empty list means
 * that sh, bash, zsh and fish each read every line as exactly its words.
 * Each case's words start with the line's program. The check runs the line
 * after `printf '%s\0'`, so the shell prints each word it reads with a NUL
 * byte after it.
 *
 * sh must be installed. A missing bash, zsh or fish is left out, unless
 * `CRUMBKIT_EVERY_SHELL` is set. This is crumbkit-test's
 * `check_shell_words`, for the page's own lines.
 */
export function shellDifferences(cases: [line: string, words: string[]][]): string[] {
  const differ: string[] = [];
  for (const reader of readers) {
    for (const [line, words] of cases) {
      const read = readLine(reader, line);
      if (read === null) {
        break;
      }
      if (JSON.stringify(read) !== JSON.stringify(words)) {
        differ.push(`${reader.name} reads ${line} as ${JSON.stringify(read)}`);
      }
    }
  }
  return differ;
}

/**
 * Returns the words that `reader` reads `line` as, what the shell wrote to
 * standard error when it wrote there, or null for a shell that is not
 * installed and may be left out.
 */
function readLine(reader: Reader, line: string): string[] | string | null {
  const script = `printf '%s\\0' ${line}\n`;
  const { ENV: _env, BASH_ENV: _bashEnv, ...inherited } = process.env;
  const result = spawnSync(
    reader.shell,
    reader.typed ? reader.options : [...reader.options, "-c", script],
    {
      env: { ...inherited, LC_ALL: "C.UTF-8", HISTFILE: "/dev/null" },
      input: reader.typed ? `set -o history\nset -o histexpand\n${script}` : "",
      encoding: "utf8",
    },
  );
  if (result.error !== undefined) {
    if (reader.shell !== "sh" && process.env[everyShell] === undefined) {
      return null;
    }
    throw new Error(`${reader.shell} does not start: ${result.error.message}`);
  }
  if (result.stderr !== "") {
    return result.stderr;
  }
  return result.stdout.split("\0").slice(0, -1);
}
