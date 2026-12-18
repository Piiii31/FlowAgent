import { describe, expect, it } from "vitest";
import { aboutStep, detail, routes, STEP_NAMES, pieceName, preview, problemStep, tileTone, STEP_ABOUT } from "./labels";

describe("what a station says", () => {
  it("names the model, or that it is Claude's default", () => {
    expect(detail({ id: "a", type: "agent", prompt: "", model: "haiku" })).toBe("Haiku");
    expect(detail({ id: "a", type: "agent", prompt: "" })).toBe("Default model");
  });

  it("says what the other kinds do", () => {
    expect(
      detail({
        id: "d",
        type: "debate",
        participants: [{ model: "sonnet" }, { model: "opus" }],
        max_rounds: 3,
        stop: "agreement",
      }),
    ).toBe("Debate: Sonnet, Opus");
    expect(detail({ id: "s", type: "split", mode: "divide" })).toBe("Splits the work");
    expect(detail({ id: "s", type: "split", mode: "same" })).toBe("Same task to each");
    expect(detail({ id: "m", type: "merge", strategy: "pick_best" })).toBe("Picks the best");
    expect(detail({ id: "c", type: "checkpoint" })).toBe("Waits for you");
    expect(
      detail({ id: "l", type: "loop", max_iterations: 1, until: "", body: { nodes: [], edges: [] } }),
    ).toBe("Repeats up to 1 time");
  });

  it("colours a station by the models that run there", () => {
    expect(routes({ id: "a", type: "agent", prompt: "", model: "claude-opus-4-1" })).toEqual([
      "opus",
    ]);
    expect(
      routes({
        id: "d",
        type: "debate",
        participants: [{ model: "haiku" }, {}],
        max_rounds: 1,
        stop: "rounds",
      }),
    ).toEqual(["haiku", "plain"]);
    expect(routes({ id: "c", type: "checkpoint" })).toEqual(["control"]);
  });
});

describe("what the kinds of step are called", () => {
  it("uses plain words, whatever the file calls them", () => {
    expect(STEP_NAMES.merge).toBe("Combine");
    expect(STEP_NAMES.loop).toBe("Repeat");
    expect(STEP_NAMES.checkpoint).toBe("Pause for me");
    expect(STEP_NAMES.agent).toBe("Agent");
  });
});

describe("what a prompt can pull in", () => {
  it("is named after where it comes from", () => {
    expect(pieceName("{{pick.output}}")).toBe("pick");
    expect(pieceName("{{inputs.topic}}")).toBe("topic");
    expect(pieceName("{{polish.feedback}}")).toBe("polish feedback");
  });
});

describe("what a station quotes", () => {
  it("is the start of its instructions, on one line", () => {
    expect(preview({ id: "a", type: "agent", prompt: "Give  three\nideas" })).toBe("Give three ideas");
    const long = preview({ id: "a", type: "agent", prompt: "x".repeat(60) });
    expect(long).toBe(`${"x".repeat(40)}…`);
    expect(preview({ id: "c", type: "checkpoint", message: "Is it good?" })).toBe("Is it good?");
  });

  it("is what kind of step it is when there are none yet", () => {
    expect(preview({ id: "a", type: "agent", prompt: "  ", model: "haiku" })).toBe("Haiku");
  });
});

describe("which step a problem is about", () => {
  it("is the first step it names", () => {
    expect(problemStep("step 'agent' has no instructions", ["agent"])).toBe("agent");
    expect(problemStep("step 'b' uses the output of 'a', which is not upstream of it", ["a", "b"])).toBe("b");
  });

  it("is none when it names no step", () => {
    expect(problemStep("the flow has no steps", ["agent"])).toBeNull();
    expect(problemStep("a connection points to 'x', which is not a step here", ["agent"])).toBeNull();
  });
});

describe("the picture of a skill or connector", () => {
  it("keeps its colour, and not all are the same", () => {
    expect(tileTone("code-review")).toBe(tileTone("code-review"));
    expect(new Set(["a", "b", "c", "d", "e", "f"].map(tileTone)).size).toBeGreaterThan(1);
  });
});

describe("what each kind of step is for", () => {
  it("is said for every kind", () => {
    expect(Object.keys(STEP_ABOUT).sort()).toEqual(Object.keys(STEP_NAMES).sort());
  });
});

describe("what a step says it is doing", () => {
  const agent = (model?: string) => ({ id: "a", type: "agent" as const, prompt: "", model });

  it("names the model the step really has, not always Claude Code", () => {
    expect(aboutStep(agent("sonnet"))).toBe("Handles a task using Sonnet");
    expect(aboutStep(agent("openrouter:qwen/qwen3-coder:free"))).toBe(
      "Handles a task using qwen/qwen3-coder:free on OpenRouter",
    );
    expect(aboutStep(agent("ollama:llama3.1:8b"))).toBe("Handles a task using llama3.1:8b on Ollama");
  });

  it("says Claude Code's default when the step has no model", () => {
    expect(aboutStep(agent())).toBe("Handles a task using Claude Code's default model");
  });

  it("says a program's own choice in its own words", () => {
    expect(aboutStep(agent("gemini:"))).toBe("Handles a task using Gemini's own default");
  });

  it("is the usual line for the other kinds", () => {
    expect(aboutStep({ id: "s", type: "split", mode: "divide" })).toBe(STEP_ABOUT.split);
  });

  it("does not promise Claude Code where the kind of step does not know the model yet", () => {
    expect(STEP_ABOUT.agent).not.toMatch(/Claude/);
  });
});
