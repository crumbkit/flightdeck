import type { z } from "@crumbkit/web/zod";
import { queryOptions } from "@tanstack/react-query";
import { getJson } from "./client";
import type { routesSchema } from "./generated/workspaces-list/routesSchema";
import type { workspaceRowSchema } from "./generated/workspaces-list/workspaceRowSchema";
import { workspacesListSchema } from "./generated/workspaces-list/workspacesListSchema";
import type { checkoutStateSchema } from "./generated/workspaces-show/checkoutStateSchema";
import type { unitDetailSchema } from "./generated/workspaces-show/unitDetailSchema";
import { workspacesShowSchema } from "./generated/workspaces-show/workspacesShowSchema";

// The documents of `flightdeck workspaces list --json --full` and
// `flightdeck workspaces show --json`, which `GET /api/workspaces` and
// `GET /api/workspaces/<name>` send.

/** Whether `mxv proxy status` answered, and why not when it did not. */
export type Routes = z.infer<typeof routesSchema>;

/** One workspace as its card draws it. */
export type WorkspaceRow = z.infer<typeof workspaceRowSchema>;

/** One unit as the One workspace page's table draws it. */
export type UnitDetail = z.infer<typeof unitDetailSchema>;
export type CheckoutState = z.infer<typeof checkoutStateSchema>;
export type WorkspaceShow = z.infer<typeof workspacesShowSchema>["data"];

/**
 * How long the page waits for a workspaces reply: the server's query may
 * take its whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** The Workspaces page's query, asked again every 10 seconds while the tab is visible. */
export function workspacesQuery() {
  return queryOptions({
    queryKey: ["workspaces"],
    queryFn: ({ signal }) => getJson("/api/workspaces", workspacesListSchema, signal, deadlineMs),
    refetchInterval: 10_000,
    staleTime: 0,
  });
}

/** The One workspace page's query, asked again every 5 seconds while the tab is visible. */
export function workspaceQuery(name: string) {
  return queryOptions({
    queryKey: ["workspaces", name],
    queryFn: async ({ signal }) =>
      (
        await getJson(
          `/api/workspaces/${encodeURIComponent(name)}`,
          workspacesShowSchema,
          signal,
          deadlineMs,
        )
      ).data,
    refetchInterval: 5_000,
    staleTime: 0,
  });
}
