import { describe, expect, it } from "vitest";
import { modelName } from "../../flow/models";
import { picked } from "./Picker";

describe("what a choice in a list says", () => {
  it("passes a chosen value on, an empty one too", () => {
    expect(picked("sonnet")).toBe("sonnet");
    expect(picked("openrouter:google/gemini-2.5-flash")).toBe("openrouter:google/gemini-2.5-flash");
    expect(picked("")).toBe("");
  });

  it("never turns nothing chosen into the word null", () => {
    expect(picked(null)).toBeNull();
    expect(picked(undefined)).toBeNull();
    expect(picked(3)).toBeNull();
  });
});

describe("the name of a step's model", () => {
  it("does not show the word null or undefined for a model that was never set", () => {
    expect(modelName(undefined)).toBe("Default model");
    expect(modelName("")).toBe("Default model");
    expect(modelName("null")).toBe("Default model");
    expect(modelName("undefined")).toBe("Default model");
  });
});
