import { describe, expect, it } from "vitest";
import { SMALL_CAP_USD, smallWords, trySmall } from "./small";
import type { Flow, FlowNode } from "./types";

const flowOf = (nodes: FlowNode[], budget_usd?: number): Flow => ({
  meta: {
    flowagent: 1,
    name: "Report",
    description: "",
    requires: { skills: [], mcp: [] },
    ...(budget_usd === undefined ? {} : { budget_usd }),
  },
  body: "",
  graph: { nodes, edges: [] },
});

const agent = (id: string, model?: string): FlowNode => ({ id, type: "agent", prompt: "x", model });

describe("trying a flow small", () => {
  it("gives every Claude step the cheapest model, even one that named none", () => {
    const small = trySmall(flowOf([agent("a", "opus"), agent("b"), agent("c", "claude-sonnet-5-5")]));
    expect(small.graph.nodes.map((n) => (n as { model?: string }).model)).toEqual(["haiku", "haiku", "haiku"]);
  });

  it("leaves the steps of other providers alone: they are not Claude's to make cheaper", () => {
    const small = trySmall(flowOf([agent("a", "gemini:gemini-2.5-pro"), agent("b", "ollama:llama3.1:8b")]));
    expect(small.graph.nodes.map((n) => (n as { model?: string }).model)).toEqual([
      "gemini:gemini-2.5-pro",
      "ollama:llama3.1:8b",
    ]);
  });

  it("reaches into loops, debates, splits and merges", () => {
    const small = trySmall(
      flowOf([
        {
          id: "loop",
          type: "loop",
          max_iterations: 8,
          until: "good",
          judge_model: "opus",
          body: { nodes: [agent("inner", "opus")], edges: [] },
        },
        {
          id: "talk",
          type: "debate",
          max_rounds: 4,
          stop: "rounds",
          participants: [{ model: "opus" }, { model: "ollama:qwen" }, {}],
          judge_model: "opus",
        },
        { id: "fan", type: "split", mode: "same", model: "sonnet" },
        { id: "join", type: "merge", strategy: "combine", model: "opus" },
      ]),
    );
    const [loop, talk, fan, join] = small.graph.nodes as [any, any, any, any];
    expect(loop.judge_model).toBe("haiku");
    expect(loop.body.nodes[0].model).toBe("haiku");
    expect(talk.participants.map((p: { model?: string }) => p.model)).toEqual(["haiku", "ollama:qwen", "haiku"]);
    expect(talk.judge_model).toBe("haiku");
    expect(fan.model).toBe("haiku");
    expect(join.model).toBe("haiku");
  });

  it("keeps a pause as it is", () => {
    const pause: FlowNode = { id: "ok", type: "checkpoint", message: "Fine?" } as FlowNode;
    expect(trySmall(flowOf([pause])).graph.nodes[0]).toEqual(pause);
  });

  it("stops spending at a small amount, or at the flow's own if that is less", () => {
    expect(trySmall(flowOf([agent("a")])).meta.budget_usd).toBe(SMALL_CAP_USD);
    expect(trySmall(flowOf([agent("a")], 5)).meta.budget_usd).toBe(SMALL_CAP_USD);
    expect(trySmall(flowOf([agent("a")], 0.1)).meta.budget_usd).toBe(0.1);
  });

  it("goes round a loop twice and a debate once, at most", () => {
    const small = trySmall(
      flowOf([
        { id: "l", type: "loop", max_iterations: 8, until: "x", body: { nodes: [], edges: [] } },
        { id: "d", type: "loop", max_iterations: 1, until: "x", body: { nodes: [], edges: [] } },
        { id: "t", type: "debate", max_rounds: 4, stop: "agreement", participants: [] },
      ]),
    );
    const [l, d, t] = small.graph.nodes as [any, any, any];
    expect([l.max_iterations, d.max_iterations, t.max_rounds]).toEqual([2, 1, 1]);
  });

  it("says in its name that it is a small try, so History shows it", () => {
    expect(trySmall(flowOf([agent("a")])).meta.name).toBe("Report (small try)");
  });

  it("changes a copy, never the flow on the canvas", () => {
    const flow = flowOf([agent("a", "opus")], 5);
    const before = JSON.stringify(flow);
    trySmall(flow);
    expect(JSON.stringify(flow)).toBe(before);
  });

  it("says what it will do in plain words", () => {
    const flow = flowOf([agent("a", "opus"), agent("b", "gemini:x")]);
    expect(smallWords(flow)).toBe("Uses Haiku for 1 step and stops at $0.25. The real flow is not changed.");
    expect(smallWords(flowOf([agent("a"), agent("b"), agent("c")]))).toContain("3 steps");
  });

  it("still says the limit when no step can be made cheaper", () => {
    expect(smallWords(flowOf([agent("a", "ollama:x")]))).toBe(
      "Stops at $0.25. The real flow is not changed.",
    );
  });
});
