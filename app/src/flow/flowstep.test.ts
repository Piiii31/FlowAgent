// A whole flow as one card: what walks into it, wires to it, and makes it.

import { describe, expect, it } from "vitest";
import { addFlowAsStep } from "./combine";
import { diffFlows } from "./diff";
import { allIds, allNodes, bodyOf, emptyFlow, graphAt, pathTo, renameNode } from "./graph";
import { detail, preview, routes } from "./labels";
import { planSteps } from "./plan";
import { runOrder } from "./order";
import { stepMarks } from "./step";
import type { AgentNode, Flow, FlowNode, FlowStepNode, Graph } from "./types";
import { unwire, wire } from "./wire";

const agent = (id: string, prompt = "", over: Partial<AgentNode> = {}): AgentNode => ({
  id,
  type: "agent",
  prompt,
  ...over,
});

const group = (id: string, nodes: FlowNode[], edges: string[] = [], description?: string): FlowStepNode => ({
  id,
  type: "flow",
  ...(description && { description }),
  body: { nodes, edges } as Graph,
});

function flow(nodes: FlowNode[], edges: string[] = [], meta: Partial<Flow["meta"]> = {}): Flow {
  const empty = emptyFlow();
  return { ...empty, meta: { ...empty.meta, ...meta }, graph: { nodes, edges } };
}

const research = group("research", [agent("find", "Look it up"), agent("sum", "Sum {{find.output}}")], ["find -> sum"], "Looks things up");
const base = flow([agent("start", "go"), research]);

describe("a flow step holds steps", () => {
  it("is walked like a Repeat step", () => {
    expect(bodyOf(research)?.nodes.map((n) => n.id)).toEqual(["find", "sum"]);
    expect(bodyOf(agent("x"))).toBeNull();
    expect(allIds(base.graph)).toEqual(["start", "research", "find", "sum"]);
    expect(allNodes(base.graph)).toHaveLength(4);
    expect(pathTo(base, "sum")).toEqual(["research"]);
    expect(graphAt(base, ["research"]).nodes.map((n) => n.id)).toEqual(["find", "sum"]);
  });

  it("keeps references right when a step inside is renamed", () => {
    const next = renameNode(base, "find", "search");
    expect(graphAt(next, ["research"]).nodes.map((n) => n.id)).toEqual(["search", "sum"]);
    expect((graphAt(next, ["research"]).nodes[1] as AgentNode).prompt).toBe("Sum {{search.output}}");
  });

  it("is listed with its steps one level in", () => {
    expect(planSteps(base.graph).map((s) => [s.id, s.depth])).toEqual([["start", 0], ["research", 0], ["find", 1], ["sum", 1]]);
    expect(runOrder(base.graph).map((r) => [r.node.id, r.depth])).toEqual([["start", 0], ["research", 0], ["find", 1], ["sum", 1]]);
  });

  it("says what it is on its card", () => {
    expect(detail(research)).toBe("A flow of 2 steps");
    expect(preview(research)).toBe("Looks things up");
    expect(preview(group("g", [agent("a")]))).toBe("A flow of 1 step");
    expect(routes(research)).toEqual(["control"]);
  });

  it("shows the marks of the steps inside", () => {
    const risky = group("g", [agent("a", "", { mode: "auto" }), agent("b", "", { browser: true })]);
    expect(stepMarks(risky)).toEqual(["auto", "browser"]);
  });
});

describe("a line to a flow step", () => {
  it("hands the answer to the first steps inside it", () => {
    const next = wire(base, [], "start", "research");
    const inside = graphAt(next, ["research"]).nodes as AgentNode[];
    expect(inside[0].prompt).toBe("Look it up\n\n{{start.output}}");
    expect(inside[1].prompt).toBe("Sum {{find.output}}");
  });

  // Inside the card there is no line from outside, so the words have to say it.
  it("tells a Split, Debate or Combine step at the start too", () => {
    const split = { id: "plan", type: "split", prompt: "Weigh {{inputs.idea}}" } as FlowNode;
    const bare = { id: "talk", type: "debate", participants: [] } as unknown as FlowNode;
    const card = group("g", [split, bare, agent("w", "Do it")], ["plan -> w"]);
    const loop = { id: "l", type: "loop", body: { nodes: [split], edges: [] } } as unknown as FlowNode;
    for (const holder of [card, loop]) {
      const wired = wire(flow([agent("start", "go"), holder]), [], "start", holder.id);
      const inside = graphAt(wired, [holder.id]).nodes as { prompt?: string }[];
      expect(inside[0].prompt).toBe("Weigh {{inputs.idea}}\n\n{{start.output}}");
      if (holder === card) expect(inside[1].prompt).toBe("{{start.output}}");
      const cut = unwire(wired, [], "start", holder.id);
      expect(graphAt(cut, [holder.id]).nodes).toEqual(bodyOf(holder)!.nodes);
    }
  });

  it("takes it back when the line is cut", () => {
    const cut = unwire(wire(base, [], "start", "research"), [], "start", "research");
    expect((graphAt(cut, ["research"]).nodes[0] as AgentNode).prompt).toBe("Look it up");
  });
});

describe("adding a flow as one step", () => {
  const other = flow(
    [agent("start", "about {{inputs.topic}}"), agent("end", "{{start.output}}")],
    ["start -> end"],
    { name: "Daily News!", description: "The morning news", permissions: ["WebSearch"], inputs: { topic: { type: "text", label: "Topic", required: true } } },
  );

  it("puts its steps inside one card named after it", () => {
    const { flow: next, id } = addFlowAsStep(base, other);
    expect(id).toBe("daily-news");
    expect(next.graph.nodes.map((n) => n.id)).toEqual(["start", "research", "daily-news"]);
    const card = next.graph.nodes[2] as FlowStepNode;
    expect(card.type).toBe("flow");
    expect(card.description).toBe("The morning news");
    // A name already used is changed, and the reference follows.
    expect(card.body.nodes.map((n) => n.id)).toEqual(["start-2", "end"]);
    expect(card.body.edges).toEqual(["start-2 -> end"]);
    expect((card.body.nodes[1] as AgentNode).prompt).toBe("{{start-2.output}}");
  });

  it("brings its questions and permissions with it", () => {
    const { flow: next } = addFlowAsStep(base, other);
    expect(next.meta.permissions).toEqual(["WebSearch"]);
    expect(next.meta.inputs?.topic.label).toBe("Topic");
    expect(next.meta.name).toBe(base.meta.name);
  });

  it("is fed by the step it follows, down to the first step inside", () => {
    const { flow: next, id } = addFlowAsStep(base, other, [], "start");
    expect(next.graph.edges).toEqual([`start -> ${id}`]);
    const inside = (next.graph.nodes[2] as FlowStepNode).body.nodes as AgentNode[];
    expect(inside[0].prompt).toContain("{{start.output}}");
    expect(inside[1].prompt).not.toContain("{{start.output}}");
  });

  it("is joined to nothing when the step named is not beside it", () => {
    expect(addFlowAsStep(base, other, [], "find").flow.graph.edges).toEqual([]);
    expect(addFlowAsStep(base, other, [], null).flow.graph.edges).toEqual([]);
  });

  it("can go inside a Repeat step or another flow step", () => {
    const { flow: next, id } = addFlowAsStep(base, other, ["research"]);
    expect(graphAt(next, ["research"]).nodes.map((n) => n.id)).toEqual(["find", "sum", id]);
  });

  it("gives two copies of the same flow different names", () => {
    const once = addFlowAsStep(flow([]), other);
    const twice = addFlowAsStep(once.flow, other);
    expect(twice.id).toBe("daily-news-2");
    expect(new Set(allIds(twice.flow.graph)).size).toBe(allIds(twice.flow.graph).length);
  });

  it("makes a name of its own when the flow's name has no letters in it", () => {
    const { id } = addFlowAsStep(flow([]), flow([agent("a")], [], { name: "!!!" }));
    expect(id).toBe("flow");
  });
});

describe("what a change to a flow step would do", () => {
  it("names the steps changed inside it", () => {
    const changed = flow([agent("start", "go"), group("research", [agent("find", "Look harder"), agent("sum", "Sum {{find.output}}")], ["find -> sum"], "Looks things up")]);
    expect(diffFlows(base, changed).changed).toEqual([{ id: "find", what: ["what it is told"] }]);
  });
});
