import type { z } from "@crumbkit/web/zod";
import { queryOptions } from "@tanstack/react-query";
import { getJson } from "./client";
import type { graphRowSchema } from "./generated/workflows-list/graphRowSchema";
import { workflowsListSchema } from "./generated/workflows-list/workflowsListSchema";
import type { actorKindSchema } from "./generated/workflows-show/actorKindSchema";
import type { citeSchema } from "./generated/workflows-show/citeSchema";
import { edgeKindSchema } from "./generated/workflows-show/edgeKindSchema";
import type { freshnessSchema } from "./generated/workflows-show/freshnessSchema";
import type { laneSchema } from "./generated/workflows-show/laneSchema";
import type { nodeKindSchema } from "./generated/workflows-show/nodeKindSchema";
import type { placedSchema } from "./generated/workflows-show/placedSchema";
import type { workflowGraphSchema } from "./generated/workflows-show/workflowGraphSchema";
import { workflowsShowSchema } from "./generated/workflows-show/workflowsShowSchema";

// The documents of `flightdeck workflows list --json --full` and
// `flightdeck workflows show <slug> --json`, which `GET /api/workflows` and
// `GET /api/workflows/<slug>` send. The graph is a
// flightdeck/workflow-graph/v1 record, which the server has checked.

/** One graph as the Workflows switch names it. */
export type GraphRow = z.infer<typeof graphRowSchema>;

/** A place in a source the agent read: a JSON pointer or a line range. */
export type Cite = z.infer<typeof citeSchema>;
export type Actor = z.infer<typeof actorKindSchema>;
export type Lane = z.infer<typeof laneSchema>;
export type NodeKind = z.infer<typeof nodeKindSchema>;
export type EdgeKind = z.infer<typeof edgeKindSchema>;
export const edgeKinds = edgeKindSchema.options;

/** A live record that a binding placed: its path, title and flow version. */
export type Placed = z.infer<typeof placedSchema>;

/** Whether what the graph reads has changed since the agent read it. */
export type Freshness = z.infer<typeof freshnessSchema>;

/**
 * Returns the graph as the page reads it. flightdeck leaves out a node's
 * `blocks` when it is true, `conditional` when it is false and `refs` when
 * it is empty, and the published schema names no defaults, so this fills
 * them in. The schema also allows null in a field that flightdeck leaves
 * out, and each one that the page compares becomes undefined.
 */
export function readGraph(record: z.infer<typeof workflowGraphSchema>) {
  return {
    ...record,
    groups: record.groups.map((group) => ({ ...group, cite: group.cite ?? undefined })),
    nodes: record.nodes.map((node) => ({
      ...node,
      blocks: node.blocks ?? true,
      conditional: node.conditional ?? false,
      refs: node.refs ?? [],
      cite: node.cite ?? undefined,
      detail: node.detail ?? undefined,
      group: node.group ?? undefined,
    })),
    edges: record.edges.map((edge) => ({ ...edge, label: edge.label ?? undefined })),
  };
}
export type Graph = ReturnType<typeof readGraph>;
export type Group = Graph["groups"][number];
export type GraphNode = Graph["nodes"][number];
export type Edge = Graph["edges"][number];

/** Returns the show document's data with its graph as the page reads it. */
function readShow({ data }: z.infer<typeof workflowsShowSchema>) {
  return { ...data, graph: data.graph && readGraph(data.graph) };
}
export type WorkflowShow = ReturnType<typeof readShow>;

/**
 * How long the page waits for a workflows reply: the server's queries may
 * take their whole 10 seconds, and the reply then has to arrive.
 */
const deadlineMs = 15_000;

/** The Workflows list, asked again every 30 seconds while the tab is visible. */
export function workflowsQuery() {
  return queryOptions({
    queryKey: ["workflows"],
    queryFn: ({ signal }) => getJson("/api/workflows", workflowsListSchema, signal, deadlineMs),
    refetchInterval: 30_000,
    staleTime: 0,
  });
}

/** One graph, asked again every 15 seconds while the tab is visible. */
export function workflowQuery(slug: string) {
  return queryOptions({
    queryKey: ["workflows", slug],
    queryFn: async ({ signal }) =>
      readShow(await getJson(`/api/workflows/${slug}`, workflowsShowSchema, signal, deadlineMs)),
    refetchInterval: 15_000,
    staleTime: 0,
  });
}
