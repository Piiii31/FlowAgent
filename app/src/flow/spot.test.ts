import { describe, expect, it } from "vitest";
import { addNode, COLUMN, emptyFlow, ROW } from "./graph";
import { put } from "./spot";
import type { AgentNode, Flow } from "./types";
import { addAfter } from "./wire";

const agent = (id: string, prompt = ""): AgentNode => ({ id, type: "agent", prompt });

function flowWith(nodes: Flow["graph"]["nodes"], edges: string[] = []): Flow {
  return { ...emptyFlow(), graph: { nodes, edges } };
}

const chain = flowWith([agent("a"), agent("b", "{{a.output}}")], ["a -> b"]);
const make = (flow: Flow, after: string | null) => addAfter(flow, [], "agent", after);
const nothingMoved = new Map<string, { x: number; y: number }>();

describe("a step picked on the canvas", () => {
  it("is joined to what it was asked after, and left to find its own place", () => {
    const done = put(chain, [], { after: "b" }, make, nothingMoved);
    expect(done.flow.graph.edges).toEqual(["a -> b", "b -> agent"]);
    expect(done.places).toBeNull();
  });

  it("lands where the line was let go, and nothing else moves", () => {
    const done = put(chain, [], { after: "b", place: { x: 900, y: 340 } }, make, nothingMoved);
    expect(done.places).toEqual({
      a: { x: 0, y: 0 },
      b: { x: COLUMN, y: 0 },
      agent: { x: 900, y: 300 },
    });
  });

  it("goes below a step that is already in its place", () => {
    const moved = new Map([["a", { x: 0, y: 0 }]]);
    const done = put(chain, [], { after: "a" }, make, moved);
    expect(done.places!.agent).toEqual({ x: COLUMN, y: ROW });
  });

  it("takes the place of the step after it when put into a line", () => {
    const moved = new Map([["a", { x: 0, y: 0 }]]);
    const done = put(chain, [], { after: "a", before: "b" }, make, moved);
    expect(done.flow.graph.edges).toEqual(["a -> agent", "agent -> b"]);
    expect((done.flow.graph.nodes[1] as AgentNode).prompt).toBe("{{agent.output}}");
    expect(done.places).toEqual({
      a: { x: 0, y: 0 },
      b: { x: 2 * COLUMN, y: 0 },
      agent: { x: COLUMN, y: 0 },
    });
  });

  it("can be put in front of the first step", () => {
    const done = put(chain, [], { before: "a" }, make, nothingMoved);
    expect(done.flow.graph.edges).toEqual(["a -> b", "agent -> a"]);
    expect((done.flow.graph.nodes[0] as AgentNode).prompt).toBe("{{agent.output}}");
  });

  it("puts several new boxes under the old ones rather than over them", () => {
    const two = (flow: Flow) => addNode(addNode(flow, [], "agent").flow, [], "checkpoint");
    const done = put(chain, [], {}, two, new Map([["a", { x: 0, y: 0 }]]));
    expect(done.places!.agent.y).toBeGreaterThanOrEqual(ROW);
    expect(done.places!.checkpoint.y).toBeGreaterThanOrEqual(ROW);
  });
});
