import { describe, expect, it } from "vitest";
import { connectorProblems, fromReport, usedBy, withConnector } from "./connectorStatus";
import { emptyFlow } from "./graph";
import { problemStep } from "./labels";
import type { Flow, FlowNode } from "./types";

const agent = (id: string, mcp?: string[]): FlowNode => ({ id, type: "agent", prompt: "x", mcp });
const debate = (id: string, ...speakers: (string[] | undefined)[]): FlowNode => ({
  id,
  type: "debate",
  participants: speakers.map((mcp) => (mcp ? { mcp } : {})),
  max_rounds: 2,
  stop: "rounds",
});
const flowOf = (...nodes: FlowNode[]): Flow => ({ ...emptyFlow(), graph: { nodes, edges: [] } });

describe("fromReport", () => {
  it("keeps what it understands", () => {
    for (const status of ["connected", "needs-auth", "failed", "unchecked"])
      expect(fromReport({ status, missing: [] }).status).toBe(status);
    expect(fromReport({ status: "missing-key", missing: ["A"] })).toEqual({
      status: "missing-key",
      missing: ["A"],
    });
  });

  it("counts a server that never answered as not starting", () => {
    expect(fromReport({ status: "pending", missing: [] }).status).toBe("failed");
  });

  it("does not guess at a word it has not seen", () => {
    expect(fromReport({ status: "new-word", missing: [] }).status).toBe("unknown");
  });
});

describe("usedBy", () => {
  it("is an agent's own connectors, and everything a debate's speakers hold", () => {
    expect(usedBy(agent("a", ["github"]))).toEqual(["github"]);
    expect(usedBy(agent("a"))).toEqual([]);
    expect(usedBy(debate("d", ["x", "y"], undefined, ["y", "z"]))).toEqual(["x", "y", "z"]);
    expect(usedBy({ id: "s", type: "split", mode: "same" })).toEqual([]);
  });
});

describe("withConnector", () => {
  it("gives an agent the connector once, and takes it away again", () => {
    expect(withConnector(agent("a", ["x"]), "y", true)).toEqual({ mcp: ["x", "y"] });
    expect(withConnector(agent("a", ["x"]), "x", true)).toEqual({ mcp: ["x"] });
    expect(withConnector(agent("a", ["x", "y"]), "x", false)).toEqual({ mcp: ["y"] });
  });

  it("does the same for every speaker of a debate, leaving no empty list behind", () => {
    const node = debate("d", ["x"], undefined);
    expect(withConnector(node, "y", true)).toEqual({
      participants: [{ mcp: ["x", "y"] }, { mcp: ["y"] }],
    });
    expect(withConnector(node, "x", false)).toStrictEqual({ participants: [{}, {}] });
  });
});

describe("connectorProblems", () => {
  const states = {
    keyless: { status: "missing-key" as const, missing: ["A_TOKEN"] },
    broken: { status: "failed" as const, missing: [] },
    closed: { status: "needs-auth" as const, missing: [] },
    fine: { status: "connected" as const, missing: [] },
    unknown: { status: "unchecked" as const, missing: [] },
  };

  it("lets a missing key stop a run, and only tells of the rest", () => {
    const flow = flowOf(agent("one", ["keyless", "fine"]), agent("two", ["broken", "closed", "unknown"]));
    expect(connectorProblems(flow, states)).toEqual({
      blocking: ["Step 'one': keyless is missing a key (A_TOKEN)."],
      notes: ["Step 'two': broken does not start.", "Step 'two': closed needs sign-in."],
    });
  });

  it("names the step inside a Repeat step, so pressing the line goes there", () => {
    const loop: FlowNode = {
      id: "again",
      type: "loop",
      body: { nodes: [agent("inner", ["keyless"])], edges: [] },
      until: "done",
      max_iterations: 3,
    } as FlowNode;
    const { blocking } = connectorProblems(flowOf(loop), states);
    expect(blocking).toHaveLength(1);
    expect(problemStep(blocking[0], ["again", "inner"])).toBe("inner");
  });

  it("says nothing of a connector no step uses", () => {
    expect(connectorProblems(flowOf(agent("a")), states)).toEqual({ blocking: [], notes: [] });
  });
});
