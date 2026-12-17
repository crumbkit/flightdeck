/**
 * The characters that crumbkit's `escaped` escapes: control characters,
 * format characters, and U+2028 and U+2029, the line and paragraph
 * separators. A terminal shows none of them as itself.
 */
const HIDDEN = /[\p{Cc}\p{Cf}\u2028\u2029]/u;

/** The same characters, each matched on its own. */
const EACH_HIDDEN = /[\p{Cc}\p{Cf}\u2028\u2029]/gu;

/** The characters of a word that a shell reads as itself, in sh, bash, zsh and fish. */
const PLAIN = /^[A-Za-z0-9_./:,=+@%-]+$/;

/** Returns whether `text` holds a character that `escapedText` escapes. */
export function hidden(text: string): boolean {
  return HIDDEN.test(text);
}

/** Returns the escape of one hidden character, as Rust's `char::escape_default` writes it. */
function escapeOf(character: string): string {
  switch (character) {
    case "\t":
      return "\\t";
    case "\n":
      return "\\n";
    case "\r":
      return "\\r";
    default:
      return `\\u{${(character.codePointAt(0) ?? 0).toString(16)}}`;
  }
}

/**
 * Returns `text` as crumbkit's `escaped` returns it: each hidden character
 * as its escape, such as `\n` or `\u{200b}`, and the rest as it is.
 */
export function escapedText(text: string): string {
  return text.replace(EACH_HIDDEN, escapeOf);
}

/**
 * Returns `text` as one word that sh, bash, zsh and fish each read back as
 * `text`, with crumbkit's rule: as it is when it holds only ASCII letters,
 * digits and `-_./:,=+@%` and starts with neither `=` nor `%`, and otherwise
 * between single quotes, with each `'` and `\` outside them as `\'` and `\\`.
 * The empty text is `''`. The line editor reads its text back with it, so
 * it quotes every text; a command that the page prints uses `shellWord`.
 */
export function quotedWord(text: string): string {
  if (text === "") {
    return "''";
  }
  if (PLAIN.test(text) && !/^[=%]/.test(text)) {
    return text;
  }
  return text
    .split(/(['\\])/)
    .map((part) => {
      if (part === "'" || part === "\\") {
        return `\\${part}`;
      }
      return part === "" ? "" : `'${part}'`;
    })
    .join("");
}

/**
 * Returns `text` as one word of a printed command, through `quotedWord`, or
 * null when it holds a hidden character, which crumbkit prints only in
 * JSON, or a backtick. flightdeck's Rust `word` has the same rule.
 */
export function shellWord(text: string): string | null {
  return hidden(text) || text.includes("`") ? null : quotedWord(text);
}

/**
 * Returns `words` as one command line, each word through `shellWord`, or
 * null when a word cannot be one word. The page shows that line with
 * `escapedLine` and offers no copy of it.
 */
export function shellLine(words: readonly string[]): string | null {
  const quoted = words.map(shellWord);
  return quoted.includes(null) ? null : quoted.join(" ");
}

/** Returns `words` joined by spaces, each with its hidden characters escaped, to show and not to copy. */
export function escapedLine(words: readonly string[]): string {
  return words.map(escapedText).join(" ");
}

/** A command line as the page shows it, and whether the page offers to copy it. */
export type ShownLine = { text: string; copyable: boolean };

/**
 * Returns the line of `words` to show: the line that `shellLine` gives, or
 * the escaped words without a copy when a word cannot be one word.
 */
export function shownLine(words: readonly string[]): ShownLine {
  const line = shellLine(words);
  return line === null
    ? { text: escapedLine(words), copyable: false }
    : { text: line, copyable: true };
}

/** Returns the command that reads the board record at `path`, or null when the page cannot copy it. */
export function boardGet(path: string): string | null {
  return shellLine(["board", "get", path]);
}
