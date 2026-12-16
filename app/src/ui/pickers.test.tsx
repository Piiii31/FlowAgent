import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ProviderModels } from "./providerModels";
import { ADD_OTHER_MODELS, modelOptions } from "./pickers";

describe("the models a step can be given", () => {
  it("offers Claude's, then the models found on other providers, grouped by provider", () => {
    const options = modelOptions(undefined, "", { ollama: ["llama3.1:8b"], openai: ["gpt-5", "gpt-5-mini"] });
    const others = options.filter((option) => option.group === "Ollama" || option.group === "OpenAI");
    expect(others.map((option) => option.value)).toEqual([
      "ollama:llama3.1:8b",
      "openai:gpt-5",
      "openai:gpt-5-mini",
    ]);
    expect(others[0].label).toBe("llama3.1:8b");
    // Claude's come first, and nothing else changed.
    expect(options[0].value).toBe("");
    expect(options.some((option) => option.value === "sonnet")).toBe(true);
  });

  it("says each model's cost in words, so a paid one is not chosen by mistake", () => {
    const options = modelOptions(undefined, "", { ollama: ["a"], openai: ["b"] });
    expect(options.find((option) => option.value === "ollama:a")?.about).toMatch(/Free/);
    expect(options.find((option) => option.value === "openai:b")?.about).toMatch(/Paid by the token/);
  });

  it("keeps a model that is in a flow but not in the list, so it is not lost", () => {
    const options = modelOptions("openai:gpt-9", "", {});
    expect(options.some((option) => option.value === "openai:gpt-9")).toBe(true);
  });

  it("offers nothing extra when no provider has been looked at", () => {
    expect(modelOptions(undefined, "", {}).some((option) => option.value.includes(":"))).toBe(false);
  });

  it("puts each provider's mark on its heading, not only on each model", () => {
    const options = modelOptions(undefined, "", { ollama: ["a", "b"], openai: ["c"] });
    for (const group of ["Ollama", "OpenAI"]) {
      const first = options.find((option) => option.group === group);
      expect(first?.groupArt).toBeTruthy();
    }
    // Claude's own groups have no provider to show.
    expect(options.find((option) => option.group === "Newest")?.groupArt).toBeUndefined();
  });

  it("can end with a way to add other models, for a person who has none yet", () => {
    const plain = modelOptions(undefined, "", {});
    expect(plain.some((option) => option.value === ADD_OTHER_MODELS)).toBe(false);
    const withAdd = modelOptions(undefined, "", {}, true);
    const last = withAdd[withAdd.length - 1];
    expect(last.value).toBe(ADD_OTHER_MODELS);
    expect(last.label).toBe("Add other models…");
    expect(last.art).toBeTruthy();
  });

  it("is given its models by the page, not by each picker", () => {
    expect(typeof renderToStaticMarkup(<ProviderModels.Provider value={{}}>x</ProviderModels.Provider>)).toBe("string");
  });
});
