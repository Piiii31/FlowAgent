import { describe, expect, it } from "vitest";
import {
  aboutWords,
  catalogsToFetch,
  contextWords,
  featuredModels,
  firstProvider,
  makerChoices,
  priceWords,
  readyProviders,
  searchModels,
  shortName,
  toolsWords,
  type ModelInfo,
} from "./modelSearch";
import type { ProviderStatus } from "../api";

const model = (id: string, over: Partial<ModelInfo> = {}): ModelInfo => ({
  id,
  name: id,
  free: false,
  tools: null,
  context: null,
  inputPrice: null,
  outputPrice: null,
  ...over,
});

const LIST: ModelInfo[] = [
  model("meta-llama/llama-3.3-70b-instruct:free", {
    name: "Meta: Llama 3.3 70B Instruct (free)",
    free: true,
    tools: false,
  }),
  model("google/gemini-2.5-flash", {
    name: "Google: Gemini 2.5 Flash",
    tools: true,
    inputPrice: 0.3,
    outputPrice: 2.5,
  }),
  model("qwen/qwen3-coder:free", { name: "Qwen: Qwen3 Coder (free)", free: true, tools: true }),
  model("openai/gpt-5", { name: "OpenAI: GPT-5", tools: true, inputPrice: 1.25, outputPrice: 10 }),
  model("mystery/model"),
];

const ids = (list: ModelInfo[]) => list.map((m) => m.id);

describe("searching models", () => {
  it("finds a model by any part of its name or its id, in any case", () => {
    expect(ids(searchModels(LIST, { query: "GEMINI", price: "any", toolsOnly: false }))).toEqual([
      "google/gemini-2.5-flash",
    ]);
    expect(ids(searchModels(LIST, { query: "qwen3-coder", price: "any", toolsOnly: false }))).toEqual([
      "qwen/qwen3-coder:free",
    ]);
  });

  it("needs every word typed, wherever they are", () => {
    expect(ids(searchModels(LIST, { query: "llama 70b", price: "any", toolsOnly: false }))).toEqual([
      "meta-llama/llama-3.3-70b-instruct:free",
    ]);
    expect(searchModels(LIST, { query: "llama gemini", price: "any", toolsOnly: false })).toEqual([]);
  });

  it("shows everything when nothing is typed, in the order given", () => {
    expect(ids(searchModels(LIST, { query: "  ", price: "any", toolsOnly: false }))).toEqual(ids(LIST));
  });

  it("keeps only the free ones, or only the paid ones", () => {
    expect(ids(searchModels(LIST, { query: "", price: "free", toolsOnly: false }))).toEqual([
      "meta-llama/llama-3.3-70b-instruct:free",
      "qwen/qwen3-coder:free",
    ]);
    expect(ids(searchModels(LIST, { query: "", price: "paid", toolsOnly: false }))).toEqual([
      "google/gemini-2.5-flash",
      "openai/gpt-5",
      "mystery/model",
    ]);
  });

  it("can keep out the models known to take no tools, and keeps those that are not known", () => {
    expect(ids(searchModels(LIST, { query: "", price: "any", toolsOnly: true }))).toEqual([
      "google/gemini-2.5-flash",
      "qwen/qwen3-coder:free",
      "openai/gpt-5",
      "mystery/model",
    ]);
  });

  it("combines free with tools: the free models that can work on this computer", () => {
    expect(ids(searchModels(LIST, { query: "", price: "free", toolsOnly: true }))).toEqual([
      "qwen/qwen3-coder:free",
    ]);
  });

  it("puts a model whose name starts with the word before one that only holds it", () => {
    const list = [model("a/xgpt-1"), model("a/gpt-2", { name: "GPT 2" }), model("b/other", { name: "GPT other" })];
    expect(ids(searchModels(list, { query: "gpt", price: "any", toolsOnly: false }))).toEqual([
      "a/gpt-2",
      "b/other",
      "a/xgpt-1",
    ]);
  });
});

describe("what a model costs, in words", () => {
  it("says free, or the price for a million tokens, or that the price is not known", () => {
    expect(priceWords(LIST[0])).toBe("Free");
    expect(priceWords(LIST[1])).toBe("$0.30 in, $2.50 out per million tokens");
    expect(priceWords(LIST[3])).toBe("$1.25 in, $10.00 out per million tokens");
    expect(priceWords(LIST[4])).toBe("Paid, price not listed");
  });

  it("keeps a very small price readable", () => {
    expect(priceWords(model("x", { inputPrice: 0.075, outputPrice: 0.3 }))).toBe(
      "$0.075 in, $0.30 out per million tokens",
    );
  });
});

describe("whether a model can use tools, in words", () => {
  it("says so when the list says, and nothing when it does not", () => {
    expect(toolsWords(LIST[1])).toEqual({ label: "Tools", tone: "good" });
    expect(toolsWords(LIST[0])).toEqual({ label: "No tools", tone: "warn" });
    expect(toolsWords(LIST[4])).toBeNull();
  });
});

describe("how much a model can read", () => {
  it("is written short", () => {
    expect(contextWords(131_072)).toBe("131k");
    expect(contextWords(1_048_576)).toBe("1M");
    expect(contextWords(8_192)).toBe("8k");
    expect(contextWords(null)).toBeNull();
  });
});

describe("the providers a person can search", () => {
  const status = (id: string, over: Partial<ProviderStatus> = {}): ProviderStatus => ({
    id,
    reach: "server",
    installed: null,
    signedIn: null,
    needsKey: true,
    hasKey: false,
    keySource: null,
    address: null,
    defaultAddress: null,
    customAddress: false,
    ...over,
  });

  it("lists servers, with whether a key is there, and leaves out Claude and the programs", () => {
    const list = readyProviders([
      status("claude", { reach: "program", needsKey: false }),
      status("gemini", { reach: "program", needsKey: false }),
      status("openrouter", { hasKey: true }),
      status("openai"),
      status("ollama", { needsKey: false }),
    ]);
    expect(list.map((p) => [p.id, p.ready])).toEqual([
      ["ollama", true],
      ["openai", false],
      ["openrouter", true],
    ]);
  });

  it("lets OpenRouter be looked through without a key, since its list is public", () => {
    const list = readyProviders([status("openrouter")]);
    expect(list[0]).toMatchObject({ id: "openrouter", ready: false, browse: true });
    const other = readyProviders([status("openai")]);
    expect(other[0]).toMatchObject({ id: "openai", ready: false, browse: false });
  });

  it("starts on OpenRouter when it can be used, else on the first that can, else on the first", () => {
    const list = readyProviders([status("openai", { hasKey: true }), status("openrouter", { hasKey: true })]);
    expect(firstProvider(list)).toBe("openrouter");
    const some = readyProviders([status("openai", { hasKey: true }), status("groq")]);
    expect(firstProvider(some)).toBe("openai");
    const none = readyProviders([status("groq"), status("mistral")]);
    expect(firstProvider(none)).toBe("groq");
    expect(firstProvider([])).toBeNull();
  });
});

describe("the short list of a provider's models, for the pickers", () => {
  const many: ModelInfo[] = [
    model("meta-llama/llama-3.3-70b-instruct:free", { name: "Meta: Llama 3.3 70B Instruct (free)", free: true, tools: false }),
    model("qwen/qwen3-coder:free", { name: "Qwen: Qwen3 Coder (free)", free: true, tools: true, context: 262144 }),
    model("google/gemini-2.0-flash-exp:free", { name: "Google: Gemini 2.0 Flash (free)", free: true, tools: true, context: 1048576 }),
    model("openai/gpt-5", { name: "OpenAI: GPT-5", tools: true, inputPrice: 1.25, outputPrice: 10 }),
    model("some-lab/odd-model", { name: "Odd", tools: true, inputPrice: 1, outputPrice: 2 }),
    model("deepseek/deepseek-chat", { name: "DeepSeek: V3", tools: true, inputPrice: 0.3, outputPrice: 0.9 }),
  ];

  it("keeps the models the person chose or uses first, then the free ones that take tools, longest reader first", () => {
    const list = featuredModels(many, ["deepseek/deepseek-chat"], 10);
    expect(list.map((m) => m.id).slice(0, 3)).toEqual([
      "deepseek/deepseek-chat",
      "google/gemini-2.0-flash-exp:free",
      "qwen/qwen3-coder:free",
    ]);
  });

  it("leaves out a free model known to take no tools", () => {
    expect(featuredModels(many, [], 10).map((m) => m.id)).not.toContain("meta-llama/llama-3.3-70b-instruct:free");
  });

  it("adds paid models from well-known makers, but not an unknown lab's", () => {
    const ids = featuredModels(many, [], 10).map((m) => m.id);
    expect(ids).toContain("openai/gpt-5");
    expect(ids).not.toContain("some-lab/odd-model");
  });

  it("never lists a model twice and stops at the most asked for", () => {
    const list = featuredModels(many, ["qwen/qwen3-coder:free"], 3);
    expect(list).toHaveLength(3);
    expect(new Set(list.map((m) => m.id)).size).toBe(3);
  });

  it("has nothing for a model the list does not hold, which the caller keeps by name", () => {
    expect(featuredModels(many, ["not/there"], 10).map((m) => m.id)).not.toContain("not/there");
  });
});

describe("how a model is shown in a picker", () => {
  it("drops the maker's name that OpenRouter puts in front", () => {
    expect(shortName(model("qwen/qwen3-coder:free", { name: "Qwen: Qwen3 Coder (free)" }))).toBe("Qwen3 Coder (free)");
    expect(shortName(model("a/b", { name: "Plain name" }))).toBe("Plain name");
    expect(shortName(model("a/b", { name: "a/b" }))).toBe("a/b");
  });

  it("says price, tools and size in one short line", () => {
    expect(aboutWords(model("a/b", { free: true, tools: true, context: 262144 }))).toBe("Free · Tools · 262k");
    expect(aboutWords(model("a/b", { tools: false, inputPrice: 1.25, outputPrice: 10 }))).toBe("$1.25 in, $10.00 out · No tools");
    expect(aboutWords(model("a/b"))).toBe("Paid, price not listed");
  });
});

describe("which model lists the pickers fetch", () => {
  const status = (id: string, over: Partial<ProviderStatus> = {}): ProviderStatus => ({
    id,
    reach: "server",
    installed: null,
    signedIn: null,
    needsKey: true,
    hasKey: false,
    keySource: null,
    address: null,
    defaultAddress: null,
    customAddress: false,
    ...over,
  });

  it("asks only the providers the person has given a key", () => {
    const ids = catalogsToFetch(
      [status("openrouter", { hasKey: true }), status("openai"), status("groq", { hasKey: true })],
      [],
    );
    expect(ids).toEqual(["openrouter", "groq"]);
  });

  it("does not ask again for a list it already has", () => {
    expect(catalogsToFetch([status("openrouter", { hasKey: true })], ["openrouter"])).toEqual([]);
  });

  it("leaves out programs and servers that need no key, which are looked at on the settings page", () => {
    expect(
      catalogsToFetch(
        [
          status("gemini", { reach: "program", needsKey: false, installed: true }),
          status("ollama", { needsKey: false }),
        ],
        [],
      ),
    ).toEqual([]);
  });
});

describe("looking through a long list by who made the models", () => {
  const list: ModelInfo[] = [
    model("qwen/a", { name: "Qwen: A" }),
    model("qwen/b", { name: "Qwen: B" }),
    model("qwen/c", { name: "Qwen: C" }),
    model("google/g1", { name: "Google: G1" }),
    model("google/g2", { name: "Google: G2" }),
    model("meta-llama/l1", { name: "Meta: L1" }),
    model("plain-id", { name: "No maker" }),
  ];

  it("counts the models of each maker, the biggest first, and ignores a model with no maker", () => {
    expect(makerChoices(list, 10)).toEqual([
      { maker: "qwen", name: "Qwen", count: 3 },
      { maker: "google", name: "Google", count: 2 },
      { maker: "meta-llama", name: "Meta", count: 1 },
    ]);
  });

  it("shows the most asked for, and nothing when there is only one maker to choose", () => {
    expect(makerChoices(list, 2).map((one) => one.maker)).toEqual(["qwen", "google"]);
    expect(makerChoices(list.filter((one) => one.id.startsWith("qwen/")), 10)).toEqual([]);
  });

  it("keeps only one maker's models when one is chosen, with the other filters as before", () => {
    const base = { query: "", price: "any", toolsOnly: false } as const;
    expect(searchModels(list, { ...base, maker: "google" }).map((one) => one.id)).toEqual(["google/g1", "google/g2"]);
    expect(searchModels(list, { ...base, maker: "google", query: "g2" }).map((one) => one.id)).toEqual(["google/g2"]);
    expect(searchModels(list, { ...base, maker: null })).toHaveLength(7);
  });
});

describe("a list that leaves out what it does not know", () => {
  const bare = { id: "a/b", name: "B", free: false, tools: null } as unknown as ModelInfo;
  it("never prints NaN, null or undefined", () => {
    expect(priceWords(bare)).toBe("Paid, price not listed");
    expect(aboutWords(bare)).toBe("Paid, price not listed");
    expect(contextWords(undefined)).toBeNull();
    expect(contextWords(Number.NaN)).toBeNull();
  });
});
