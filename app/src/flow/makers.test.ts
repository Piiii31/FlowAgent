import { describe, expect, test } from "vitest";
import { hueOf, makerLogo, makerName, makerOf, monogram } from "./makers";

describe("who made a model, from its name", () => {
  test("is the part before the slash, in lower case", () => {
    expect(makerOf("qwen/qwen3-coder:free")).toBe("qwen");
    expect(makerOf("Meta-Llama/llama-3.3-70b-instruct")).toBe("meta-llama");
    expect(makerOf("openai/gpt-4o-mini")).toBe("openai");
  });

  test("is nothing when the name has no maker in front", () => {
    expect(makerOf("qwen2.5-coder:7b")).toBeNull();
    expect(makerOf("")).toBeNull();
    expect(makerOf("/odd")).toBeNull();
  });

  test("takes only the first part when there are more", () => {
    expect(makerOf("hf.co/someone/model")).toBe("hf.co");
  });

  test("is plain text: nothing that could be markup is passed on", () => {
    expect(makerOf("<b>x</b>/model")).toBeNull();
    expect(makerOf("a b/model")).toBeNull();
  });
});

describe("how a maker is written", () => {
  test("uses the name people know", () => {
    expect(makerName("meta-llama")).toBe("Meta");
    expect(makerName("x-ai")).toBe("xAI");
    expect(makerName("mistralai")).toBe("Mistral");
    expect(makerName("google")).toBe("Google");
  });

  test("makes a readable name for one it does not know", () => {
    expect(makerName("some-new-lab")).toBe("Some New Lab");
    expect(makerName("zai")).toBe("Zai");
  });
});

describe("the logo a maker already has here", () => {
  test("is the provider's mark when Noon ships one", () => {
    expect(makerLogo("anthropic")).toBe("anthropic");
    expect(makerLogo("openai")).toBe("openai");
    expect(makerLogo("google")).toBe("gemini");
    expect(makerLogo("deepseek")).toBe("deepseek");
    expect(makerLogo("mistralai")).toBe("mistral");
  });

  test("is nothing for the rest, which get a letter tile", () => {
    expect(makerLogo("qwen")).toBeNull();
    expect(makerLogo("meta-llama")).toBeNull();
  });
});

describe("the letter tile of a maker", () => {
  test("is its first two letters, or one for a short name", () => {
    expect(monogram("qwen")).toBe("Qw");
    expect(monogram("meta-llama")).toBe("Me");
    expect(monogram("x-ai")).toBe("X");
    expect(monogram("")).toBe("?");
  });

  test("keeps the same colour for the same maker, and stays inside the wheel", () => {
    expect(hueOf("qwen")).toBe(hueOf("qwen"));
    for (const slug of ["qwen", "meta-llama", "x-ai", "nvidia", "z"]) {
      expect(hueOf(slug)).toBeGreaterThanOrEqual(0);
      expect(hueOf(slug)).toBeLessThan(360);
    }
    expect(hueOf("qwen")).not.toBe(hueOf("nvidia"));
  });
});
