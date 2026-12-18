import { describe, expect, it } from "vitest";
import { addFlow } from "./combine";
import { emptyFlow } from "./graph";
import { addStyled, drawable, iconOf, newCards, sameCard, styleOf } from "./styles";
import type { Flow, StepStyle } from "./types";

const poster: StepStyle = {
  name: "Make a poster",
  about: "Turns a topic into a poster",
  group: "tools",
  tone: "lime",
  icon: ["M4 4h16v16H4z", "M8 14l3-3 2 2 3-4"],
  prompt: "Design a poster for:\n{{previous}}",
  model: "sonnet",
};

const withNode = (flow: Flow, id: string): Flow => ({
  ...flow,
  graph: { nodes: [...flow.graph.nodes, { id, type: "agent", prompt: "Go" }], edges: flow.graph.edges },
});

describe("what may be drawn", () => {
  it("lets path letters and numbers through", () => {
    for (const line of ["M4 4h16v16H4z", "M12 3.5 L20.25-1e2 Z", "m1,2c3 4 5 6 7 8"]) {
      expect(drawable(line)).toBe(true);
    }
  });

  it("refuses everything else, so no markup can ride along in a picture", () => {
    for (const line of [
      "<script>alert(1)</script>",
      "M0 0 <svg>",
      "javascript:alert(1)",
      "url(#x)",
      "L1 1",
      "",
      " ",
      "M0 0 ' onload='x",
      "M".padEnd(601, "1"),
      42,
      null,
    ]) {
      expect(drawable(line)).toBe(false);
    }
  });

  it("gives the lines of a card, or none when any of them may not be drawn", () => {
    expect(iconOf(poster)).toEqual(["M4 4h16v16H4z", "M8 14l3-3 2 2 3-4"]);
    expect(iconOf({ ...poster, icon: ["M0 0h1", "<svg onload=x>"] })).toBeNull();
    expect(iconOf({ ...poster, icon: [] })).toBeNull();
    expect(iconOf({ ...poster, icon: Array(7).fill("M0 0h1") })).toBeNull();
    expect(iconOf(null)).toBeNull();
  });
});

describe("telling cards apart", () => {
  it("calls two cards the same when they say the same, whatever they are called", () => {
    expect(sameCard(poster, { ...poster })).toBe(true);
    expect(sameCard({ ...poster, group: undefined, tone: undefined }, { ...poster, group: "ai", tone: "rose" })).toBe(
      true,
    );
    expect(sameCard(poster, { ...poster, name: "Make a banner" })).toBe(false);
    expect(sameCard(poster, { ...poster, icon: ["M0 0h1"] })).toBe(false);
  });

  it("lists the cards a flow brings that the person does not keep", () => {
    const other = { ...poster, name: "Other" };
    expect(newCards({ poster, other }, { mine: poster })).toEqual([["other", other]]);
    expect(newCards({ poster }, { mine: poster })).toEqual([]);
    expect(newCards(undefined, {})).toEqual([]);
  });

  it("leaves out a card that cannot be drawn", () => {
    expect(newCards({ bad: { ...poster, icon: ["<svg>"] } }, {})).toEqual([]);
  });

  it("finds the card a step was made from", () => {
    const flow = { ...emptyFlow(), meta: { ...emptyFlow().meta, styles: { poster } } };
    expect(styleOf({ id: "a", type: "agent", prompt: "x", style: "poster" }, flow.meta.styles)).toBe(poster);
    expect(styleOf({ id: "a", type: "agent", prompt: "x", style: "gone" }, flow.meta.styles)).toBeNull();
    expect(styleOf({ id: "a", type: "agent", prompt: "x" }, flow.meta.styles)).toBeNull();
    expect(styleOf({ id: "a", type: "split", mode: "same" }, flow.meta.styles)).toBeNull();
  });
});

describe("adding a step from a card", () => {
  it("makes an agent step, carries the card, and reads the step before it", () => {
    const start = withNode(emptyFlow(), "notes");
    const { flow, id } = addStyled(start, [], "poster", poster, "notes");
    expect(id).toBe("poster");
    expect(flow.meta.styles).toEqual({ poster });
    const step = flow.graph.nodes.find((n) => n.id === "poster");
    expect(step).toMatchObject({
      type: "agent",
      style: "poster",
      model: "sonnet",
      prompt: "Design a poster for:\n{{notes.output}}",
    });
    expect(flow.graph.edges).toContain("notes -> poster");
  });

  it("asks a question before the run when nothing comes before it", () => {
    const { flow } = addStyled(emptyFlow(), [], "poster", poster, null);
    expect(flow.graph.nodes[0]).toMatchObject({ prompt: "Design a poster for:\n{{inputs.work}}" });
    expect(flow.meta.inputs?.work).toMatchObject({ type: "text", required: true });
    expect(flow.graph.edges).toEqual([]);
  });

  it("carries a card once, and uses it again for a second step", () => {
    const first = addStyled(withNode(emptyFlow(), "notes"), [], "poster", poster, "notes");
    const second = addStyled(first.flow, [], "poster", poster, first.id);
    expect(Object.keys(second.flow.meta.styles ?? {})).toEqual(["poster"]);
    expect(second.id).toBe("poster-2");
    expect(second.flow.graph.nodes.find((n) => n.id === "poster-2")).toMatchObject({ style: "poster" });
  });

  it("keeps a different card that wants the same name under a new one", () => {
    const first = addStyled(emptyFlow(), [], "poster", poster, null);
    const banner = { ...poster, name: "Make a banner" };
    const second = addStyled(first.flow, [], "poster", banner, null);
    expect(Object.keys(second.flow.meta.styles ?? {}).sort()).toEqual(["poster", "poster-2"]);
    expect(second.flow.graph.nodes.find((n) => n.id === "poster-2")).toMatchObject({ style: "poster-2" });
  });

  it("starts from the model, effort and skills the card names", () => {
    const card = { ...poster, model: "openrouter:google/gemini-2.5-flash", effort: "low", skills: ["design"] };
    const { flow } = addStyled(emptyFlow(), [], "poster", card, null, "haiku");
    expect(flow.graph.nodes[0]).toMatchObject({
      model: "openrouter:google/gemini-2.5-flash",
      effort: "low",
      skills: ["design"],
    });
  });

  it("uses the flow's own model when the card names none", () => {
    const { flow } = addStyled(emptyFlow(), [], "poster", { ...poster, model: undefined }, null, "haiku");
    expect(flow.graph.nodes[0]).toMatchObject({ model: "haiku" });
  });
});

describe("putting two flows together", () => {
  const made = (key: string, card: StepStyle): Flow => {
    const flow = addStyled(emptyFlow(), [], key, card, null).flow;
    return flow;
  };

  it("brings the other flow's cards along", () => {
    const { flow } = addFlow(emptyFlow(), made("poster", poster));
    expect(flow.meta.styles).toEqual({ poster });
  });

  it("does not copy a card both flows already carry", () => {
    const { flow } = addFlow(made("poster", poster), made("poster", poster));
    expect(Object.keys(flow.meta.styles ?? {})).toEqual(["poster"]);
  });

  it("keeps a clashing card under a new name, and points its steps at it", () => {
    const banner = { ...poster, name: "Make a banner" };
    const { flow } = addFlow(made("poster", poster), made("poster", banner));
    expect(flow.meta.styles?.poster).toEqual(poster);
    const key = Object.keys(flow.meta.styles ?? {}).find((k) => k !== "poster")!;
    expect(flow.meta.styles?.[key]).toEqual(banner);
    const steps = flow.graph.nodes.map((n) => (n.type === "agent" ? n.style : undefined));
    expect(steps).toEqual(["poster", key]);
  });
});
