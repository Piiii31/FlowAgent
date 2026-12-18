import { describe, expect, it } from "vitest";
import {
  addNode,
  allNodes,
  connect,
  disconnect,
  COLUMN,
  PER_ROW,
  freeSpot,
  makeRoom,
  pinned,
  ROW,
  dropMcpServer,
  duplicateNode,
  emptyFlow,
  graphAt,
  isInView,
  references,
  layout,
  pathTo,
  removeNode,
  renameNode,
  updateNode,
  validPath,
} from "./graph";
import type { AgentNode, DebateNode, Flow, FlowNode, LoopNode } from "./types";
import { addAfter } from "./wire";

const agent = (id: string, prompt = ""): AgentNode => ({ id, type: "agent", prompt });

function flowWith(nodes: Flow["graph"]["nodes"], edges: string[] = []): Flow {
  return { ...emptyFlow(), graph: { nodes, edges } };
}

describe("adding and removing", () => {
  it("gives each new node a free id, even across loop bodies", () => {
    let flow = emptyFlow();
    const first = addNode(flow, [], "agent");
    expect(first.id).toBe("agent");
    const loop = addNode(first.flow, [], "loop");
    const body = (graphAt(loop.flow, []).nodes[1] as LoopNode).body;
    expect(body.nodes[0].id).toBe("agent-2");
    const third = addNode(loop.flow, [], "agent");
    expect(third.id).toBe("agent-3");
    flow = third.flow;
    expect(graphAt(flow, []).nodes.map((n) => n.id)).toEqual(["agent", "loop", "agent-3"]);
  });

  it("adds inside a loop body", () => {
    const loop = addNode(emptyFlow(), [], "loop");
    const inside = addNode(loop.flow, [loop.id], "checkpoint");
    expect(graphAt(inside.flow, [loop.id]).nodes).toHaveLength(2);
    expect(graphAt(inside.flow, []).nodes).toHaveLength(1);
  });

  it("takes a removed node's edges with it", () => {
    const flow = flowWith([agent("a"), agent("b"), agent("c")], ["a -> b", "b -> c"]);
    const next = removeNode(flow, [], "b");
    expect(next.graph.nodes.map((n) => n.id)).toEqual(["a", "c"]);
    expect(next.graph.edges).toEqual([]);
  });
});

describe("connecting", () => {
  const flow = flowWith([agent("a"), agent("b"), agent("c")], ["a -> b", "b -> c"]);

  it("refuses cycles, self-loops and doubles", () => {
    expect(() => connect(flow, [], "c", "a")).toThrow(/circle/);
    expect(() => connect(flow, [], "a", "a")).toThrow(/itself/);
    expect(() => connect(flow, [], "a", "b")).toThrow(/already/);
    expect(connect(flow, [], "a", "c").graph.edges).toContain("a -> c");
  });

  it("disconnects", () => {
    expect(disconnect(flow, [], "a", "b").graph.edges).toEqual(["b -> c"]);
  });
});

describe("renaming", () => {
  const flow = flowWith(
    [
      agent("old", "start"),
      {
        id: "l",
        type: "loop",
        max_iterations: 2,
        until: "{{ old.output }} is covered",
        body: { nodes: [agent("x", "{{old.output}} and {{old-2.output}}")], edges: [] },
      },
      { id: "m", type: "merge", strategy: "combine", prompt: "{{old.feedback}}" },
      agent("old-2"),
    ],
    ["old -> l", "old -> m"],
  );

  it("follows the id through edges and templates", () => {
    const next = renameNode(flow, "old", "fresh");
    expect(next.graph.edges).toEqual(["fresh -> l", "fresh -> m"]);
    const loop = next.graph.nodes[1] as LoopNode;
    expect(loop.until).toBe("{{fresh.output}} is covered");
    expect((loop.body.nodes[0] as AgentNode).prompt).toBe(
      "{{fresh.output}} and {{old-2.output}}",
    );
    expect(next.graph.nodes[2]).toMatchObject({ prompt: "{{fresh.feedback}}" });
    expect(next.graph.nodes[0].id).toBe("fresh");
  });

  it("refuses ids that are taken or not allowed", () => {
    for (const bad of ["x", "inputs", "has space", "", "a.b"]) {
      expect(() => renameNode(flow, "old", bad), bad).toThrow();
    }
    expect(renameNode(flow, "old", "old")).toBe(flow);
  });
});

describe("editing", () => {
  it("drops optional settings that are emptied, and keeps required ones", () => {
    const flow = flowWith([{ ...agent("a", "hi"), model: "opus", skills: ["pdf"] }]);
    const next = updateNode(flow, [], "a", { model: "", skills: [], prompt: "" });
    expect(next.graph.nodes[0]).toEqual({ id: "a", type: "agent", prompt: "" });
  });
});

describe("layout", () => {
  it("puts each step in its own column and centres the rows", () => {
    const flow = flowWith(
      [agent("s"), agent("up"), agent("down"), agent("end")],
      ["s -> up", "s -> down", "up -> end", "down -> end"],
    );
    const at = layout(flow.graph);
    expect(at.s.x).toBeLessThan(at.up.x);
    expect(at.up.x).toBe(at.down.x);
    expect(at.end.x).toBeGreaterThan(at.up.x);
    expect(at.up.y).toBeLessThan(at.down.y);
    expect(at.s.y).toBe((at.up.y + at.down.y) / 2);
  });

  it("leaves room under a step that may start helpers, for their cards", () => {
    const apart = (nodes: FlowNode[]) => {
      const at = layout({ nodes, edges: [] });
      return at[nodes[1].id].y - at[nodes[0].id].y;
    };
    const plain = apart([agent("a"), agent("b")]);
    const helped = apart([{ ...agent("a"), helpers: true } as FlowNode, agent("b")]);
    const auto = apart([{ ...agent("a"), mode: "auto" } as FlowNode, agent("b")]);
    const inside = apart([
      {
        id: "again",
        type: "loop",
        max_iterations: 2,
        until: "",
        body: { nodes: [{ ...agent("in"), helpers: true } as FlowNode], edges: [] },
      },
      agent("b"),
    ]);
    expect(helped).toBeGreaterThan(plain);
    expect(auto).toBe(helped);
    expect(inside).toBe(helped);
  });

  it("leaves room under a step for the cards of its connectors", () => {
    const apart = (nodes: FlowNode[]) => {
      const at = layout({ nodes, edges: [] });
      return at[nodes[1].id].y - at[nodes[0].id].y;
    };
    const withTools = (...mcp: string[]) => ({ ...agent("a"), mcp }) as FlowNode;
    const plain = apart([agent("a"), agent("b")]);
    const one = apart([withTools("x"), agent("b")]);
    const three = apart([withTools("x", "y", "z"), agent("b")]);
    const debate = {
      id: "a",
      type: "debate",
      max_rounds: 2,
      stop: "rounds",
      participants: [{ mcp: ["x", "y"] }, { mcp: ["y", "z"] }],
    } as FlowNode;
    // The model's own card fits in the room every step has.
    expect(apart([agent("a"), agent("b")])).toBe(plain);
    expect(one).toBeGreaterThan(plain);
    expect(three).toBeGreaterThan(one);
    // A debate holds each connector once, however many speakers have it.
    expect(apart([debate, agent("b")])).toBe(three);
    // Helpers need room of their own, on top.
    expect(apart([{ ...withTools("x"), helpers: true } as FlowNode, agent("b")])).toBeGreaterThan(one);
  });

  it("wraps a long chain into rows, so that it can be read and not scrolled along", () => {
    const names = Array.from({ length: 15 }, (_, i) => `s${i}`);
    const edges = names.slice(1).map((name, i) => `${names[i]} -> ${name}`);
    const at = layout(flowWith(names.map((name) => agent(name)), edges).graph);
    const xs = names.map((name) => at[name].x);
    const width = Math.max(...xs) - Math.min(...xs);
    // Never wider than a row holds, however long the chain.
    expect(width).toBeLessThanOrEqual(COLUMN * (PER_ROW - 1));
    // A row after another, each one reading left to right.
    expect(at.s0.y).toBeLessThan(at[`s${PER_ROW}`].y);
    expect(at[`s${PER_ROW}`].x).toBe(at.s0.x);
    expect(at.s1.x).toBeGreaterThan(at.s0.x);
    // No two boxes on top of each other.
    const spots = new Set(names.map((name) => `${at[name].x},${at[name].y}`));
    expect(spots.size).toBe(names.length);
  });

  it("leaves a short flow as it was: one row, centred", () => {
    const names = ["a", "b", "c", "d", "e"];
    const edges = ["a -> b", "b -> c", "c -> d", "d -> e"];
    const at = layout(flowWith(names.map((name) => agent(name)), edges).graph);
    expect(new Set(names.map((name) => at[name].y)).size).toBe(1);
    expect(at.e.x).toBe(COLUMN * 4);
  });

  it("keeps the branches of a long flow apart when it wraps", () => {
    const names = ["a", "b", "c", "d", "e", "f", "g", "h", "x", "y"];
    // A chain of eight, with a second branch beside its first and last.
    const edges = ["a -> b", "b -> c", "c -> d", "d -> e", "e -> f", "f -> g", "g -> h", "a -> x", "x -> y", "y -> h"];
    const at = layout(flowWith(names.map((name) => agent(name)), edges).graph);
    const spots = new Set(names.map((name) => `${at[name].x},${at[name].y}`));
    expect(spots.size).toBe(names.length);
  });

  it("copes with a cycle that is still being typed", () => {
    const at = layout({ nodes: [agent("a"), agent("b")], edges: ["a -> b", "b -> a"] });
    expect(Object.keys(at)).toEqual(["a", "b"]);
  });
});

describe("what a prompt can refer to", () => {
  const flow: Flow = {
    ...flowWith(
      [
        agent("first"),
        {
          id: "polish",
          type: "loop",
          max_iterations: 2,
          until: "",
          body: { nodes: [agent("draft"), agent("edit")], edges: ["draft -> edit"] },
        },
        agent("last"),
      ],
      ["first -> polish", "polish -> last"],
    ),
  };
  flow.meta = { ...flow.meta, inputs: { topic: { type: "text", required: true } } };

  it("offers inputs and every step that runs before", () => {
    expect(references(flow, [], "last")).toEqual([
      "{{inputs.topic}}",
      "{{first.output}}",
      "{{polish.output}}",
    ]);
    expect(references(flow, [], "first")).toEqual(["{{inputs.topic}}"]);
  });

  it("inside a loop, adds the loop's last round and what led to the loop", () => {
    expect(references(flow, ["polish"], "edit")).toEqual([
      "{{inputs.topic}}",
      "{{first.output}}",
      "{{polish.output}}",
      "{{polish.feedback}}",
      "{{draft.output}}",
    ]);
  });
});

it("takes a removed MCP server out of every step that used it", () => {
  const flow = flowWith([
    { ...agent("a"), mcp: ["git", "web"] },
    { id: "d", type: "debate", participants: [{ mcp: ["git"] }, {}], max_rounds: 2, stop: "rounds" },
    { id: "l", type: "loop", max_iterations: 2, until: "ok", body: { nodes: [{ ...agent("x"), mcp: ["git"] }], edges: [] } },
  ]);
  flow.meta.requires.mcp = [
    { name: "git", config: {} },
    { name: "web", config: {} },
  ];

  const next = dropMcpServer(flow, "git");

  expect(next.meta.requires.mcp.map((s) => s.name)).toEqual(["web"]);
  const [a, d, l] = next.graph.nodes as [AgentNode, DebateNode, LoopNode];
  expect(a.mcp).toEqual(["web"]);
  expect(d.participants).toEqual([{}, {}]);
  expect(l.body.nodes[0]).not.toHaveProperty("mcp");
});

it("lists every node, a loop's body right after the loop", () => {
  const flow = flowWith([
    { id: "l", type: "loop", max_iterations: 2, until: "ok", body: { nodes: [agent("x")], edges: [] } },
    agent("z"),
  ]);
  expect(allNodes(flow.graph).map((n) => n.id)).toEqual(["l", "x", "z"]);
});

describe("what a new flow and a new step start with", () => {
  it("gives a new flow the chosen spending limit", () => {
    expect(emptyFlow(1).meta.budget_usd).toBe(1);
    expect(emptyFlow(null).meta.budget_usd).toBeUndefined();
    expect(emptyFlow().meta.budget_usd).toBeUndefined();
  });

  it("gives a new step the chosen model, also the first one inside a repeat", () => {
    const agentStep = addAfter(emptyFlow(), [], "agent", null, "opus");
    expect(graphAt(agentStep.flow, []).nodes[0]).toMatchObject({ model: "opus" });

    const repeat = addAfter(emptyFlow(), [], "loop", null, "haiku");
    expect(graphAt(repeat.flow, [repeat.id]).nodes[0]).toMatchObject({ model: "haiku" });
  });
});

describe("where you are after going back", () => {
  it("drops the loops that are no longer there", () => {
    const { flow, id } = addNode(emptyFlow(), [], "loop");
    expect(validPath(flow, [id])).toEqual([id]);
    expect(validPath(emptyFlow(), [id])).toEqual([]);
    expect(validPath(flow, [id, "gone"])).toEqual([id]);
  });
});

describe("finding a step wherever it is", () => {
  it("gives the loops to go into", () => {
    const { flow, id } = addNode(emptyFlow(), [], "loop");
    const inner = (flow.graph.nodes[0] as LoopNode).body.nodes[0].id;
    expect(pathTo(flow, id)).toEqual([]);
    expect(pathTo(flow, inner)).toEqual([id]);
    expect(pathTo(flow, "nowhere")).toBeNull();
  });
});

describe("isInView", () => {
  const screen = { width: 600, height: 400 };
  const box = { x: 100, y: 100, width: 200, height: 80 };

  it("a box wholly on the screen", () => {
    expect(isInView(box, { x: 0, y: 0, zoom: 1 }, screen)).toBe(true);
  });

  it("a box with any edge off it", () => {
    expect(isInView({ ...box, x: 500 }, { x: 0, y: 0, zoom: 1 }, screen)).toBe(false);
    expect(isInView(box, { x: -150, y: 0, zoom: 1 }, screen)).toBe(false);
    expect(isInView({ ...box, y: 350 }, { x: 0, y: 0, zoom: 1 }, screen)).toBe(false);
  });

  it("zooming out can bring it in", () => {
    expect(isInView({ ...box, x: 700 }, { x: 0, y: 0, zoom: 0.5 }, screen)).toBe(true);
  });
});

describe("an Output step", () => {
  it("starts blank, so it shows what the step before it made", () => {
    const { flow, id } = addNode(emptyFlow(), [], "output");
    expect(id).toBe("output");
    expect(flow.graph.nodes[0]).toEqual({ id: "output", type: "output" });
  });

  it("follows the step it reads when that step is renamed", () => {
    const flow = flowWith([agent("draft"), { id: "show", type: "output", from: "{{draft.output}}" }], ["draft -> show"]);
    const next = renameNode(flow, "draft", "final");
    expect(next.graph.nodes[1]).toMatchObject({ id: "show", from: "{{final.output}}" });
  });
});

describe("duplicating a step", () => {
  it("copies its settings under a new name, fed by the same steps", () => {
    const flow = flowWith(
      [agent("read"), { ...agent("write", "Use {{read.output}}"), model: "opus" }, agent("check")],
      ["read -> write", "write -> check"],
    );
    const { flow: next, id } = duplicateNode(flow, [], "write");
    expect(id).toBe("write-2");
    expect(next.graph.nodes.map((n) => n.id)).toEqual(["read", "write", "write-2", "check"]);
    expect(next.graph.nodes[2]).toEqual({ ...next.graph.nodes[1], id: "write-2" });
    expect(next.graph.edges).toEqual(["read -> write", "write -> check", "read -> write-2"]);
  });

  it("counts on from a number the name already ends in", () => {
    const flow = flowWith([agent("agent"), agent("agent-2")]);
    expect(duplicateNode(flow, [], "agent-2").id).toBe("agent-3");
  });

  it("gives the steps inside a Repeat step new names, and points the copy at them", () => {
    const loop: LoopNode = {
      id: "polish",
      type: "loop",
      max_iterations: 3,
      until: "{{agent.output}} is good",
      body: {
        nodes: [
          agent("agent", "Draft with {{polish.feedback}}"),
          agent("agent-2", "Check {{agent.output}}"),
        ],
        edges: ["agent -> agent-2"],
      },
    };
    const { flow: next, id } = duplicateNode(flowWith([loop]), [], "polish");
    expect(id).toBe("polish-2");
    const copy = next.graph.nodes[1] as LoopNode;
    expect(copy.body.nodes.map((n) => n.id)).toEqual(["agent-3", "agent-4"]);
    expect(copy.body.edges).toEqual(["agent-3 -> agent-4"]);
    expect(copy.until).toBe("{{agent-3.output}} is good");
    expect((copy.body.nodes[0] as AgentNode).prompt).toBe("Draft with {{polish-2.feedback}}");
    expect((copy.body.nodes[1] as AgentNode).prompt).toBe("Check {{agent-3.output}}");
    // The original is as it was.
    expect(next.graph.nodes[0]).toEqual(loop);
  });

  it("works inside a Repeat step", () => {
    const loop: LoopNode = {
      id: "l",
      type: "loop",
      max_iterations: 2,
      until: "good",
      body: { nodes: [agent("one")], edges: [] },
    };
    const { flow: next, id } = duplicateNode(flowWith([loop]), ["l"], "one");
    expect(graphAt(next, ["l"]).nodes.map((n) => n.id)).toEqual(["one", id]);
    expect(id).toBe("one-2");
  });
});

describe("where boxes go when the drawing changes", () => {
  const flow = flowWith([agent("a"), agent("b"), agent("c")], ["a -> b", "b -> c"]);

  it("takes every box as it is now, dragged or not", () => {
    const moved = new Map([["b", { x: 7, y: 9 }]]);
    expect(pinned(flow.graph, moved)).toEqual({
      a: { x: 0, y: 0 },
      b: { x: 7, y: 9 },
      c: { x: 2 * COLUMN, y: 0 },
    });
  });

  it("moves what comes after along, to make room in a line", () => {
    expect(makeRoom(pinned(flow.graph, new Map()), flow.graph, "b")).toEqual({
      a: { x: 0, y: 0 },
      b: { x: 2 * COLUMN, y: 0 },
      c: { x: 3 * COLUMN, y: 0 },
    });
  });

  it("goes down until there is nothing underneath", () => {
    const places = { a: { x: 0, y: 0 }, b: { x: 10, y: ROW } };
    expect(freeSpot(places, { x: 0, y: 0 })).toEqual({ x: 0, y: 2 * ROW });
    expect(freeSpot(places, { x: 3 * COLUMN, y: 0 })).toEqual({ x: 3 * COLUMN, y: 0 });
  });
});
