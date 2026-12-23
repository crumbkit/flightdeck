import { useQuery, useQueryClient } from "@tanstack/react-query";
import { journeyRecordQuery } from "@/api/journeys";
import { parseRecord, type RecordStep } from "./model";
import { type Titles, titlesOf } from "./run";

/**
 * Returns each step's title by its id, from the journey at `path` and each
 * shared steps record it uses, read from Board, or an empty map while they
 * load. A step that the journey no longer has keeps its id.
 */
export function useTitles(path: string): Titles {
  const client = useQueryClient();
  const record = useQuery(journeyRecordQuery(path));
  const steps = record.data === undefined ? [] : parseRecord(record.data).steps;
  const uses = steps.flatMap((step) => (step.kind === "use" ? [step.path] : []));
  // One query reads every shared record through the cache, rather than
  // `useQueries`, which would add its code to the page's first load.
  const shared = useQuery({
    queryKey: ["journeys", "titles", path, uses],
    queryFn: async () => {
      const texts = await Promise.all(
        uses.map((each) => client.ensureQueryData(journeyRecordQuery(each))),
      );
      return new Map(uses.map((each, index) => [each, parseRecord(texts[index] ?? "").steps]));
    },
    enabled: uses.length > 0,
    staleTime: 60_000,
  });
  return titlesOf(steps, shared.data ?? new Map<string, RecordStep[]>());
}
