import { describe, expect, it } from "vitest";
import { asks, callStep, given, missing } from "./call";
import type { Flow } from "./types";

const flow = (nodes: Flow["graph"]["nodes"], inputs: Flow["meta"]["inputs"] = {}): Flow => ({
  meta: { flowagent: 1, name: "Swarm", description: "", inputs, requires: { skills: [], mcp: [] } },
  body: "",
  graph: { nodes, edges: [] },
});

const research = flow([], {
  subject: { type: "text", required: true, label: "What to study" },
  depth: { type: "text", required: false, default: "short" },
  site: { type: "url", required: false },
});

describe("what a called flow asks for", () => {
  it("lists every input, the first one starting as what the step before made", () => {
    const list = asks(research, "pick");
    expect(list.map((a) => a.name)).toEqual(["subject", "depth", "site"]);
    expect(list[0]).toMatchObject({ label: "What to study", required: true, start: "{{pick.output}}" });
    expect(list[1].start).toBe("");
  });

  it("starts empty when nothing comes before it", () => {
    expect(asks(research, null)[0].start).toBe("");
  });

  it("does not insist on an input that has a default, and says what kind of thing is wanted", () => {
    const list = asks(research, null);
    expect(list[1].required).toBe(false);
    expect(list[2].hint).toBe("a web address");
    // "text" is what the file calls it, not something to read in an empty box.
    expect(list[0].hint).toBe("some words");
  });

  it("gives only the inputs that were answered, and names the ones still owed", () => {
    const list = asks(research, null);
    const answers = { subject: "  ", depth: "long", site: "" };
    expect(given(answers)).toEqual({ depth: "long" });
    expect(missing(list, answers)).toEqual(["What to study"]);
    expect(missing(list, { ...answers, subject: "bees" })).toEqual([]);
  });
});

describe("adding a call", () => {
  const agent = (id: string) => ({ id, type: "agent" as const, prompt: "x" });

  it("adds a step that names the flow, with an empty body to be filled in", () => {
    const { flow: next, id } = callStep(flow([agent("pick")]), "Deep Research", { subject: "{{pick.output}}" });
    expect(id).toBe("deep-research");
    const card = next.graph.nodes[1];
    expect(card).toMatchObject({ type: "flow", calls: "Deep Research", with: { subject: "{{pick.output}}" } });
    expect(card.type === "flow" && card.body.nodes).toEqual([]);
  });

  it("draws the line from the step before, and does not give the input twice", () => {
    const { flow: next, id } = callStep(flow([agent("pick")]), "Research", { subject: "{{pick.output}}" }, [], "pick");
    expect(next.graph.edges).toEqual([`pick -> ${id}`]);
    const card = next.graph.nodes[1];
    expect(card.type === "flow" && card.with).toEqual({ subject: "{{pick.output}}" });
  });

  it("gives the first empty input the answer when a line is drawn to it", () => {
    const { flow: next } = callStep(flow([agent("pick")]), "Research", { subject: "" }, [], "pick");
    const card = next.graph.nodes[1];
    expect(card.type === "flow" && card.with).toEqual({ subject: "{{pick.output}}" });
  });

  it("keeps two calls of one flow apart", () => {
    const once = callStep(flow([]), "Research", {});
    const twice = callStep(once.flow, "Research", {});
    expect(twice.id).toBe("research-2");
  });
});
