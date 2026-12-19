import { describe, expect, it } from "vitest";
import { effortsFor, family, MODELS, modelAbout, modelName, supportsAuto, validEffort } from "./models";

describe("the models Claude Code offers", () => {
  it("has the newest names and fixed older versions, each once", () => {
    const ids = MODELS.map((model) => model.id);
    expect(ids).toEqual(expect.arrayContaining(["fable", "opus", "sonnet", "haiku"]));
    expect(ids).toEqual(expect.arrayContaining(["claude-opus-4-6", "claude-sonnet-4-5"]));
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("names them for people, and leaves unknown ids alone", () => {
    expect(modelName("haiku")).toBe("Haiku");
    expect(modelName("claude-opus-4-6")).toBe("Opus 4.6");
    expect(modelName(undefined)).toBe("Default model");
    expect(modelName("claude-something-9")).toBe("claude-something-9");
  });

  it("says what a role means rather than showing the word", () => {
    expect(modelName("strong")).toBe("Your strong model");
    expect(modelName("cheap")).toBe("Your cheap model");
  });

  it("offers only the thinking levels a model has", () => {
    // The newest models cannot have thinking turned off.
    expect(effortsFor("opus")).not.toContain("off");
    expect(effortsFor("claude-sonnet-5-5")).not.toContain("off");
    expect(effortsFor("claude-opus-4-8")).toContain("off");
    expect(effortsFor("claude-opus-4-6")).not.toContain("xhigh");
    expect(effortsFor("claude-haiku-4-5")).toEqual(["off"]);
    expect(effortsFor(undefined)).toContain("high");
    expect(effortsFor("my-own-model")).toContain("off");
  });

  it("drops a level the model does not have", () => {
    expect(validEffort("claude-opus-4-6", "xhigh")).toBeUndefined();
    expect(validEffort("claude-opus-4-6", "high")).toBe("high");
    expect(validEffort("opus", undefined)).toBeUndefined();
  });

  it("knows which models can run in auto mode", () => {
    expect(supportsAuto("opus")).toBe(true);
    expect(supportsAuto("claude-opus-4-6")).toBe(true);
    expect(supportsAuto("claude-haiku-4-5")).toBe(false);
    expect(supportsAuto(undefined)).toBe(true);
  });
});

describe("what a model list shows beside each model", () => {
  it("draws every listed model by its family", () => {
    expect(["haiku", "sonnet", "opus", "fable"].map(family)).toEqual(["haiku", "sonnet", "opus", "fable"]);
    expect(family("claude-sonnet-4-5")).toBe("sonnet");
    expect(MODELS.map((m) => family(m.id))).not.toContain("other");
  });

  it("has a drawing for no model and for a typed-in one", () => {
    expect(family(undefined)).toBe("default");
    expect(family("")).toBe("default");
    expect(family("my-own-model")).toBe("other");
  });

  it("says what a model is for, and that a fixed version does not move on", () => {
    expect(modelAbout("haiku")).toBe("Quick and cheap, for simple steps");
    expect(modelAbout("claude-opus-5")).toBe("Stays on this version");
    expect(modelAbout(undefined)).toBe("Whatever Claude Code uses");
    expect(modelAbout("my-own-model")).toBe("Typed in by hand");
  });
});
