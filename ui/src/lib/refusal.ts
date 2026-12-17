import type { FailureDocument } from "@/api/client";
import { fieldErrorOf } from "@/api/failure";
import { tokenize } from "./tokens";

/**
 * Returns the start and end, in characters, of the word in a run's line
 * that a refusal names, or null when the failure is no refusal or the line
 * has no such word. The line's words are read as a shell reads them, so a
 * quoted value is one word. The server writes an option as one word, such
 * as `--limit=101`, so the word that starts with the refused argument is
 * marked. A positional argument has no word of its own, so the last word
 * that equals the refused value is marked instead, with its quotes.
 */
export function refusedSpan(
  line: string,
  problem: FailureDocument | null,
): [number, number] | null {
  const marked = fieldErrorOf(problem, "");
  if (marked === null) {
    return null;
  }
  const value = problem?.fields?.value;
  const { tokens } = tokenize(line);
  const named = tokens.find(
    (token) => token.value === marked.name || token.value.startsWith(`${marked.name}=`),
  );
  const valued =
    typeof value === "string" || typeof value === "number"
      ? tokens.findLast((token) => token.value === String(value))
      : undefined;
  const token = named ?? valued;
  return token === undefined ? null : [token.start, token.end];
}
