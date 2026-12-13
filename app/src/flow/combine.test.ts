import { describe, expect, it } from "vitest";
import { addFlow, below } from "./combine";
import { ROW, emptyFlow } from "./graph";
import type { AgentNode, Flow, LoopNode } from "./types";

const agent = (id: string, prompt = ""): AgentNode => ({ id, type: "agent", prompt });

function flow(
  nodes: Flow["graph"]["nodes"],
  edges: string[] = [],
  meta: Partial<Flow["meta"]> = {},
): Flow {
  const empty = emptyFlow();
  return { ...empty, meta: { ...empty.meta, ...meta }, graph: { nodes, edges } };
}

const step = (f: Flow, id: string) => f.graph.nodes.find((n) => n.id === id) as AgentNode;
const asks = (label: string) => ({ type: "text" as const, label, required: true });

describe("adding one flow to another", () => {
  it("keeps both flows' steps and lines, and leaves the first one's name", () => {
    const a = flow([agent("write")], [], { name: "A" });
    const b = flow([agent("check"), agent("send", "{{check.output}}")], ["check -> send"], { name: "B" });
    const { flow: both, ids } = addFlow(a, b);
    expect(both.meta.name).toBe("A");
    expect(both.graph.nodes.map((n) => n.id)).toEqual(["write", "check", "send"]);
    expect(both.graph.edges).toEqual(["check -> send"]);
    expect(ids).toEqual(["check", "send"]);
  });

  it("renames steps whose names are taken, and what refers to them", () => {
    const a = flow([agent("agent")]);
    const b = flow(
      [
        agent("agent"),
        { id: "l", type: "loop", max_iterations: 2, until: "{{agent.output}} is good", body: { nodes: [agent("x", "{{agent.output}}")], edges: [] } },
      ],
      ["agent -> l"],
    );
    const { flow: both, ids } = addFlow(a, b);
    expect(ids).toEqual(["agent-2", "l"]);
    expect(both.graph.edges).toEqual(["agent-2 -> l"]);
    const loop = both.graph.nodes[2] as LoopNode;
    expect(loop.until).toBe("{{agent-2.output}} is good");
    expect((loop.body.nodes[0] as AgentNode).prompt).toBe("{{agent-2.output}}");
  });

  it("asks a shared question once, and keeps two that differ apart", () => {
    const a = flow([agent("a", "{{inputs.topic}}")], [], {
      inputs: { topic: asks("Topic"), who: asks("For whom") },
    });
    const b = flow([agent("b", "{{inputs.topic}} for {{ inputs.who }}")], [], {
      inputs: { topic: asks("Topic"), who: asks("Which team") },
    });
    const { flow: both } = addFlow(a, b);
    expect(Object.keys(both.meta.inputs!)).toEqual(["topic", "who", "who-2"]);
    expect(step(both, "b").prompt).toBe("{{inputs.topic}} for {{inputs.who-2}}");
  });

  it("lets steps do what either flow allowed, within the first one's limit", () => {
    const a = flow([], [], { permissions: ["Read"], budget_usd: 1 });
    const b = flow([agent("b")], [], { permissions: ["Read", "WebSearch"], budget_usd: 5 });
    expect(addFlow(a, b).flow.meta.permissions).toEqual(["Read", "WebSearch"]);
    expect(addFlow(a, b).flow.meta.budget_usd).toBe(1);
    expect(addFlow(flow([]), b).flow.meta.budget_usd).toBe(5);
    expect(addFlow(flow([]), flow([agent("c")])).flow.meta).not.toHaveProperty("permissions");
  });

  it("keeps two connectors that share a name but not their settings", () => {
    const skill = { repo: "o/r", path: "skills/s", ref: "abc" };
    const a = flow([], [], {
      requires: { skills: [skill], mcp: [{ name: "git", config: { v: 1 } }] },
    });
    const b = flow([{ ...agent("b"), mcp: ["git"], may_change: ["git"] } as ReturnType<typeof agent>], [], {
      requires: { skills: [skill], mcp: [{ name: "git", config: { v: 2 } }] },
    });
    const { flow: both } = addFlow(a, b);
    expect(both.meta.requires.skills).toEqual([skill]);
    expect(both.meta.requires.mcp.map((s) => s.name)).toEqual(["git", "git-2"]);
    expect(step(both, "b").mcp).toEqual(["git-2"]);
    expect((step(both, "b") as { may_change?: string[] }).may_change).toEqual(["git-2"]);
  });
});

it("places what was added under what was there", () => {
  const there = [{ x: 0, y: -75 }, { x: 272, y: 75 }];
  const added = { c: { x: 0, y: -75 }, d: { x: 0, y: 75 } };
  // One row below the lowest of what is there.
  const top = 75 + ROW;
  expect(below(there, added)).toEqual({ c: { x: 0, y: top }, d: { x: 0, y: top + 150 } });
  expect(below([], added)).toEqual(added);
});
