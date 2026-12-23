import { describe, expect, it } from "vitest";
import { developmentFlow } from "../../tests/fixtures/workflows";
import { workflowGraphSchema } from "./generated/workflows-show/workflowGraphSchema";
import { readGraph } from "./workflows";

/** Reads the development flow with one group, node and edge in place of its own. */
function read(group: object, node: object, edge: object) {
  return readGraph(
    workflowGraphSchema.parse({
      ...developmentFlow.data.graph,
      groups: [{ id: "plan", label: "Plan", kind: "phase", ...group }],
      nodes: [{ id: "a", label: "A", kind: "gate", lane: "lead", ...node }],
      edges: [{ from: "a", to: "a", kind: "loop", ...edge }],
    }),
  );
}

describe("readGraph", () => {
  it("fills in what flightdeck leaves out of a node, and keeps what it states", () => {
    expect(read({}, {}, {}).nodes[0]).toMatchObject({ blocks: true, conditional: false, refs: [] });

    const stated = { blocks: false, conditional: true, refs: ["/tasks/a.md"] };
    expect(read({}, stated, {}).nodes[0]).toMatchObject(stated);
  });

  it("reads null as a field that is left out", () => {
    const graph = read({ cite: null }, { cite: null, detail: null, group: null }, { label: null });

    expect(graph.groups[0]?.cite).toBeUndefined();
    expect(graph.nodes[0]).toMatchObject({ cite: undefined, detail: undefined, group: undefined });
    expect(graph.edges[0]?.label).toBeUndefined();
  });
});
