import { useQuery, useQueryClient } from "@tanstack/react-query";
import { describeFailure } from "@/api/failure";
import { journeyRecordQuery } from "@/api/journeys";
import { useBoard } from "./address";
import { parseRecord, type RecordStep } from "./model";
import { type Reading, type Titles, titlesOf } from "./run";

/**
 * Returns each step's title by its id, from the journey at `path` and each
 * shared steps record it uses, read from Board, and whether those records
 * are all read. A record that could not be read is named with the reason,
 * and the other records' titles still show.
 */
export function useTitles(path: string): { titles: Titles; reading: Reading } {
  const client = useQueryClient();
  const board = useBoard();
  const record = useQuery(journeyRecordQuery(board, path));
  const steps = record.data === undefined ? [] : parseRecord(record.data).steps;
  const uses = steps.flatMap((step) => (step.kind === "use" ? [step.path] : []));
  // One query reads every shared record through the cache, rather than
  // `useQueries`, which would add its code to the page's first load. Each
  // record settles on its own, so one that fails leaves the others' titles.
  const shared = useQuery({
    queryKey: ["journeys", board, "titles", path, uses],
    queryFn: async () => {
      // A shared record may use others in turn, so each round reads the
      // records the last round named, as deep as `titlesOf` follows them.
      const results: { path: string; result: PromiseSettledResult<string> | undefined }[] = [];
      let round = uses;
      for (let depth = 0; depth < 8 && round.length > 0; depth += 1) {
        const settled = await Promise.allSettled(
          round.map((each) => client.ensureQueryData(journeyRecordQuery(board, each))),
        );
        results.push(...round.map((each, index) => ({ path: each, result: settled[index] })));
        const seen = new Set(results.map((each) => each.path));
        round = [
          ...new Set(
            settled.flatMap((each) =>
              each.status === "fulfilled"
                ? parseRecord(each.value).steps.flatMap((step) =>
                    step.kind === "use" && !seen.has(step.path) ? [step.path] : [],
                  )
                : [],
            ),
          ),
        ];
      }
      return results;
    },
    enabled: uses.length > 0,
    staleTime: 60_000,
  });
  const read = new Map<string, RecordStep[]>();
  const failures: { path: string; words: string }[] = [];
  for (const each of shared.data ?? []) {
    if (each.result?.status === "fulfilled") {
      read.set(each.path, parseRecord(each.result.value).steps);
    } else {
      failures.push({ path: each.path, words: describeFailure(each.result?.reason) });
    }
  }
  if (record.isError) {
    failures.unshift({ path, words: describeFailure(record.error) });
  }
  return { titles: titlesOf(steps, read), reading: readingOf() };

  function readingOf(): Reading {
    if (failures.length > 0) {
      return { kind: "unread", failures };
    }
    if (record.isPending || (uses.length > 0 && shared.isPending)) {
      return { kind: "reading" };
    }
    return { kind: "read" };
  }
}
