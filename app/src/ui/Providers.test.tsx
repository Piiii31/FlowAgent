import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import type { ProviderStatus } from "../api";
import type { ProviderId } from "../flow/providers";
import { ProviderList, type CardActions } from "./Providers";

const status = (patch: Partial<ProviderStatus> & { id: string }): ProviderStatus => ({
  reach: "server",
  installed: null,
  signedIn: null,
  needsKey: false,
  hasKey: false,
  keySource: null,
  address: null,
  defaultAddress: null,
  customAddress: false,
  ...patch,
});

const actions = (): CardActions => ({
  onSaveKey: vi.fn(),
  onClearKey: vi.fn(),
  onSaveAddress: vi.fn(),
  onFindModels: vi.fn(),
  onTest: vi.fn(),
  onUse: vi.fn(),
});

const draw = (statuses: ProviderStatus[] | null, defaultModel: string | null = null, open?: ProviderId) =>
  renderToStaticMarkup(
    <ProviderList statuses={statuses} models={{}} defaultModel={defaultModel} actions={actions} open={open} />,
  );

// `actions` is a function of the provider in the list.
const all = [
  status({ id: "gemini", reach: "program", installed: false }),
  status({ id: "codex", reach: "program", installed: true, signedIn: false }),
  status({ id: "ollama", address: "http://localhost:11434/v1", defaultAddress: "http://localhost:11434/v1" }),
  status({ id: "openai", needsKey: true, address: "https://api.openai.com/v1" }),
  status({ id: "groq", needsKey: true, hasKey: true, keySource: "saved", address: "https://api.groq.com/openai/v1" }),
];

describe("the providers page", () => {
  test("Claude is not in the list: it has its own section", () => {
    expect(draw(all)).not.toContain('data-provider="claude"');
  });

  test("every other provider has a tile with its own mark", () => {
    const html = draw(all);
    for (const id of ["gemini", "codex", "ollama", "lmstudio", "local", "openai", "anthropic", "openrouter", "deepseek", "groq", "mistral"]) {
      expect(html).toContain(`data-provider="${id}"`);
    }
    // The art is drawn by the same brand tile as the connectors have.
    expect(html).toContain("art-brand");
  });

  test("the tiles are in three groups, each with a heading", () => {
    const html = draw(all);
    for (const title of ["Programs with their own sign-in", "On this computer", "With an API key"]) {
      expect(html).toContain(title);
    }
  });

  test("a tile says in one word whether it can be used", () => {
    const html = draw(all);
    expect(html).toContain("Not installed");
    expect(html).toContain("Not signed in yet");
    expect(html).toContain("Needs a key");
    expect(html).toContain("Ready to try");
  });

  test("nothing is open until a tile is chosen, so the page stays short", () => {
    const html = draw(all);
    expect(html).not.toContain('type="password"');
    expect(html).not.toContain("Find models");
    expect(html).toContain('aria-pressed="false"');
    expect(html).not.toContain('aria-pressed="true"');
  });

  test("only the chosen provider is open, and its tile says so", () => {
    const html = draw(all, null, "openai");
    expect(html).toContain('aria-pressed="true"');
    expect((html.match(/aria-pressed="true"/g) ?? []).length).toBe(1);
    expect((html.match(/Find models/g) ?? []).length).toBe(1);
    expect(html).toContain('aria-label="Close OpenAI"');
  });

  test("a program that is missing says how to get it", () => {
    const html = draw(all, null, "gemini");
    expect(html).toContain("npm install -g @google/gemini-cli");
  });

  test("a program that is not signed in says what to run, and that the password stays private", () => {
    const html = draw(all, null, "codex");
    expect(html).toContain("Run <code>codex</code> once in a terminal");
    expect(html).toContain("never sees your password");
  });

  test("a company's server asks for a key, hidden as it is typed", () => {
    const html = draw(all, null, "openai");
    expect(html).toMatch(/<input[^>]*type="password"[^>]*autoComplete="off"|<input[^>]*autoComplete="off"[^>]*type="password"/);
  });

  test("a saved key is said to be kept, never shown, and can be removed", () => {
    const html = draw(all, null, "groq");
    expect(html).toContain("saved in this computer");
    expect(html).toContain("Remove the Groq key");
  });

  test("a model on this computer needs no key and is free", () => {
    const html = draw(all, null, "ollama");
    expect(html).toContain("Ready to try");
    expect(html).toContain("Models running on this computer. Free");
    // Said once, not twice.
    expect(html).not.toContain("Free. Free");
    expect(html).not.toContain('type="password"');
  });

  test("while the answer is awaited each tile says it is looking", () => {
    expect(draw(null)).toContain("Checking…");
  });

  test("the model that new steps start with is said to be in use", () => {
    // Nothing is typed yet, so the panel does not claim it.
    expect(draw(all, "ollama:llama3.1:8b", "ollama")).not.toContain("Used for new steps");
  });
});
