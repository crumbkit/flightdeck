// The clipboard's owner (BASE-7). The page writes a command line or a
// `board get` command to the clipboard when a person asks it to. Nothing
// else reads `navigator` or writes to the clipboard: Biome refuses
// `navigator` outside this file, and src/clipboard.test.ts refuses
// clipboard write text in any other file under src/.

/**
 * Writes `text` to the clipboard. The promise rejects when the browser
 * offers no clipboard, as a page served over plain HTTP to another machine
 * has none, or when the browser refuses the write.
 */
export function copyText(text: string): Promise<void> {
  const clipboard: Clipboard | undefined = navigator.clipboard;
  if (clipboard === undefined) {
    return Promise.reject(new Error("This browser offers no clipboard."));
  }
  return clipboard.writeText(text);
}
