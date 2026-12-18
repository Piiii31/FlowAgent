import { describe, expect, it } from "vitest";
import { emptyFlow } from "./graph";
import { meetNeed, needsLeft } from "./needs";
import type { Flow, FlowNode } from "./types";

const agent = (id: string, extra: Record<string, unknown> = {}) => ({ id, type: "agent", prompt: "", ...extra }) as FlowNode;

const flowOf = (nodes: FlowNode[]): Flow => {
  const empty = emptyFlow();
  return { ...empty, graph: { nodes, edges: [] } };
};

const gmail = { service: "Gmail", search: "gmail", steps: ["read", "reply"] };

describe("a connector chosen for what a flow needs", () => {
  it("is added to the flow once and given to every step that needs it", () => {
    const flow = flowOf([agent("read"), agent("reply"), agent("other")]);
    const met = meetNeed(flow, gmail, "gmail-server", { command: "npx", args: ["gmail-mcp"] });
    expect(met.meta.requires.mcp.map((server) => server.name)).toEqual(["gmail-server"]);
    const mcp = (id: string) => (met.graph.nodes.find((node) => node.id === id) as { mcp?: string[] }).mcp;
    expect(mcp("read")).toEqual(["gmail-server"]);
    expect(mcp("reply")).toEqual(["gmail-server"]);
    expect(mcp("other")).toBeUndefined();
  });

  it("reaches a step inside a loop", () => {
    const flow = flowOf([
      { id: "again", type: "loop", max_iterations: 2, until: "", body: { nodes: [agent("read")], edges: [] } } as FlowNode,
    ]);
    const met = meetNeed(flow, { ...gmail, steps: ["read"] }, "gmail-server", { command: "x" });
    const loop = met.graph.nodes[0] as unknown as { body: { nodes: { mcp?: string[] }[] } };
    expect(loop.body.nodes[0].mcp).toEqual(["gmail-server"]);
  });

  it("leaves out a step that is gone, and still adds the connector", () => {
    const met = meetNeed(flowOf([agent("read")]), gmail, "gmail-server", { command: "x" });
    expect(met.meta.requires.mcp).toHaveLength(1);
    expect((met.graph.nodes[0] as { mcp?: string[] }).mcp).toEqual(["gmail-server"]);
  });
});

describe("what a flow still needs", () => {
  it("drops a service the steps already have a connector for", () => {
    const flow = flowOf([agent("read", { mcp: ["gmail"] }), agent("reply", { mcp: ["my-Gmail"] })]);
    const left = needsLeft([gmail, { service: "Slack", search: "slack", steps: ["reply"] }], flow);
    expect(left.map((need) => need.service)).toEqual(["Slack"]);
  });

  it("keeps a service when only some of its steps have one", () => {
    const flow = flowOf([agent("read", { mcp: ["gmail"] }), agent("reply")]);
    expect(needsLeft([gmail], flow)).toHaveLength(1);
  });

  it("keeps a service whose steps are gone from the flow", () => {
    expect(needsLeft([gmail], flowOf([agent("other")]))).toHaveLength(1);
  });
});
