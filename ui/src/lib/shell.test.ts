import { describe, expect, it } from "vitest";
import { boardGet, escapedLine, escapedText, shellLine, shellWord, shownLine } from "./shell";
import table from "./shell-words.json";
import { shellDifferences } from "./shellCheck";

describe("shellWord", () => {
  it("gives each value of the shared table the word that crumbkit gives it", () => {
    for (const { value, word } of table) {
      expect(shellWord(value), value).toBe(word);
    }
  });

  it("leaves a plain board path as it is", () => {
    expect(shellWord("/flows/development/3029fae590f5a628")).toBe(
      "/flows/development/3029fae590f5a628",
    );
  });
});

describe("a value with a backtick", () => {
  it("has no word", () => {
    for (const value of ["a`b", "`", "/tasks/a`b"]) {
      expect(shellWord(value), value).toBeNull();
    }
  });

  it("gives no line and no board get command", () => {
    expect(shellLine(["shelf", "books", "show", "a`b"])).toBeNull();
    expect(boardGet("/tasks/a`b")).toBeNull();
  });

  it("shows the words as they are and offers no copy", () => {
    expect(shownLine(["shelf", "books", "show", "a`b"])).toEqual({
      text: "shelf books show a`b",
      copyable: false,
    });
  });
});

describe("shellLine", () => {
  it("gives each value of the shared table as one word in sh, bash, zsh and fish", () => {
    const cases = table.map(({ value }): [string, string[]] => [
      shellLine(["shelf", "books", "show", value]) ?? "",
      ["shelf", "books", "show", value],
    ]);

    expect(shellDifferences(cases)).toEqual([]);
  });

  it("gives no line when a word holds a control character, a format character or a separator", () => {
    for (const word of ["a\u001b[201~b", "a\nb", "a\u0000b", "a\u009bb", "a​b", "a b"]) {
      expect(shellLine(["board", "get", word]), JSON.stringify(word)).toBeNull();
    }
  });
});

describe("escapedText", () => {
  it("writes each hidden character as crumbkit's escape and leaves the rest", () => {
    expect(escapedText("Emma​")).toBe("Emma\\u{200b}");
    expect(escapedText("a\tb\nc\rd\u001be ")).toBe("a\\tb\\nc\\rd\\u{1b}e\\u{2029}");
    expect(escapedText("Jane's notes")).toBe("Jane's notes");
  });
});

describe("shownLine", () => {
  it("shows the escaped words and offers no copy when a word holds a hidden character", () => {
    expect(shownLine(["shelf", "books", "show", "Emma​"])).toEqual({
      text: "shelf books show Emma\\u{200b}",
      copyable: false,
    });
    expect(escapedLine(["shelf", "Emma​"])).toBe("shelf Emma\\u{200b}");
  });

  it("shows the quoted line and offers a copy otherwise", () => {
    expect(shownLine(["shelf", "books", "show", "a b"])).toEqual({
      text: "shelf books show 'a b'",
      copyable: true,
    });
  });
});

describe("boardGet", () => {
  it("gives the command that reads a path, which each shell reads as the path", () => {
    const cases = table.map(({ value }): [string, string[]] => [
      boardGet(`/tasks/${value}`) ?? "",
      ["board", "get", `/tasks/${value}`],
    ]);

    expect(shellDifferences(cases)).toEqual([]);
  });

  it("gives no command for a path holding a format character", () => {
    expect(boardGet("/a‮b")).toBeNull();
  });
});

describe("values with a space, a quote or a backslash", () => {
  const values = ["a;echo two", "a\\';echo two;#", "a' --all '"];

  it("gives each the word that crumbkit gives it", () => {
    expect(values.map(shellWord)).toEqual([
      "'a;echo two'",
      "'a'\\\\\\'';echo two;#'",
      "'a'\\'' --all '\\'",
    ]);
  });

  it("copies the Workflows command with each value reading back as one word", () => {
    const cases = values.map((value): [string, string[]] => [
      boardGet(`/tasks/${value}`) ?? "",
      ["board", "get", `/tasks/${value}`],
    ]);

    expect(shellDifferences(cases)).toEqual([]);
  });
});
