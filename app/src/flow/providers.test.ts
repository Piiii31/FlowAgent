import { describe, expect, test } from "vitest";
import { isFree, joinModel, providerInfo, PROVIDERS, providerOf, splitModel } from "./providers";

describe("provider in a model name", () => {
  test("a name without one is Claude, so old flows keep working", () => {
    expect(splitModel("opus")).toEqual({ provider: "claude", model: "opus" });
    expect(splitModel(undefined)).toEqual({ provider: "claude", model: "" });
    expect(splitModel("claude-sonnet-5-5").provider).toBe("claude");
  });

  test("the word before the first colon picks the provider", () => {
    expect(splitModel("gemini:gemini-2.5-pro")).toEqual({
      provider: "gemini",
      model: "gemini-2.5-pro",
    });
    expect(splitModel("ollama:llama3.1:8b")).toEqual({ provider: "ollama", model: "llama3.1:8b" });
    expect(splitModel("Codex:gpt-5-codex").provider).toBe("codex");
    // OpenCode's own names have a slash in them, and keep it.
    expect(splitModel("opencode:anthropic/claude-sonnet-4-5")).toEqual({
      provider: "opencode",
      model: "anthropic/claude-sonnet-4-5",
    });
    expect(splitModel("openrouter:")).toEqual({ provider: "openrouter", model: "" });
  });

  test("a word that is not a provider stays in the name", () => {
    expect(splitModel("foo:bar")).toEqual({ provider: "claude", model: "foo:bar" });
  });

  test("joining undoes splitting", () => {
    for (const name of ["opus", "gemini:2.5-pro", "ollama:llama3.1:8b"]) {
      const { provider, model } = splitModel(name);
      expect(joinModel(provider, model)).toBe(name);
    }
  });

  test("only models on this computer are free", () => {
    expect(isFree("ollama:llama3.1")).toBe(true);
    expect(isFree("lmstudio:qwen")).toBe(true);
    expect(isFree("openai:gpt-5")).toBe(false);
    expect(isFree("opus")).toBe(false);
    expect(providerOf("groq:x")).toBe("groq");
  });

  test("every provider has a label, a line about it and a model to show as an example", () => {
    for (const provider of PROVIDERS) {
      expect(providerInfo(provider.id)).toBe(provider);
      expect(provider.label).not.toBe("");
      expect(provider.about).not.toBe("");
      expect(provider.example).not.toBe("");
    }
    expect(new Set(PROVIDERS.map((p) => p.id)).size).toBe(PROVIDERS.length);
  });
});
