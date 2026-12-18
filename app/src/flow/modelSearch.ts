// Finding a model among many: by name, free or paid, with tools or without. The
// list comes from the provider (`provider_catalog`); nothing here touches the
// network, and every name is text, never markup.

import type { ProviderStatus } from "../api";
import { makerName, makerOf } from "./makers";
import { PROVIDERS, type ProviderId } from "./providers";

/** One model a provider offers, with what its own list says of it. */
export interface ModelInfo {
  /** What follows `provider:` in a flow. */
  id: string;
  /** What a person calls it. The id when the provider gives no other name. */
  name: string;
  /** It costs nothing: on this computer, or given away. */
  free: boolean;
  /** `false` when the list says it takes no tools, `null` when it does not say. */
  tools: boolean | null;
  /** Tokens it can read at once. */
  context: number | null;
  /** Dollars for a million tokens read and written, when the list gives them. */
  inputPrice: number | null;
  outputPrice: number | null;
}

export type PriceFilter = "any" | "free" | "paid";

export interface Search {
  query: string;
  price: PriceFilter;
  /** Leaves out the models known to take no tools. Those not known stay. */
  toolsOnly: boolean;
  /** Only the models of one maker, such as `qwen`. */
  maker?: string | null;
}

/**
 * The models that fit, in the order the provider gave them, except that a model
 * whose name or id begins with the first word typed comes before one that only
 * holds it. Every word typed must be found, in any order.
 */
export function searchModels(list: ModelInfo[], search: Search): ModelInfo[] {
  const words = search.query.toLowerCase().split(/\s+/).filter(Boolean);
  const kept = list.filter((model) => {
    if (search.price === "free" && !model.free) return false;
    if (search.price === "paid" && model.free) return false;
    if (search.toolsOnly && model.tools === false) return false;
    if (search.maker && makerOf(model.id) !== search.maker) return false;
    const text = `${model.name} ${model.id}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  const first = words[0];
  if (!first) return kept;
  const starts = (model: ModelInfo) => {
    const parts = [model.name, model.id, model.id.split("/").pop() ?? ""];
    return parts.some((part) => part.toLowerCase().startsWith(first));
  };
  // Array.prototype.sort is stable, so each half keeps the provider's order.
  return [...kept].sort((a, b) => Number(starts(b)) - Number(starts(a)));
}

const dollars = (n: number) => `$${n < 0.1 ? n.toFixed(3).replace(/0$/, "") : n.toFixed(2)}`;

/** What using a model costs, in words. */
export function priceWords(model: ModelInfo): string {
  if (model.free) return "Free";
  if (typeof model.inputPrice !== "number" || typeof model.outputPrice !== "number") return "Paid, price not listed";
  return `${dollars(model.inputPrice)} in, ${dollars(model.outputPrice)} out per million tokens`;
}

/** Whether a model can use tools, when its list says. */
export function toolsWords(model: ModelInfo): { label: string; tone: "good" | "warn" } | null {
  if (model.tools === true) return { label: "Tools", tone: "good" };
  if (model.tools === false) return { label: "No tools", tone: "warn" };
  return null;
}

/** How much a model can read, short: 131k, 1M. */
export function contextWords(tokens: number | null | undefined): string | null {
  if (typeof tokens !== "number" || !Number.isFinite(tokens)) return null;
  if (tokens >= 1_000_000) return `${Math.round(tokens / 1_000_000)}M`;
  return `${Math.round(tokens / 1000)}k`;
}

/** A provider the search can look through. */
export interface Searchable {
  id: ProviderId;
  label: string;
  /** It can be used now: it has a key, or runs on this computer. */
  ready: boolean;
  /** Its list may be looked through even though it cannot be used yet. */
  browse: boolean;
}

/** OpenRouter's list is public, so it can be looked through before a key is saved. */
const PUBLIC_LIST: ProviderId[] = ["openrouter"];

/** The servers a person can look for models on, in the order of the settings page. */
export function readyProviders(statuses: ProviderStatus[]): Searchable[] {
  const byId = new Map(statuses.map((status) => [status.id, status]));
  return PROVIDERS.filter((info) => info.reach === "server").flatMap((info) => {
    const status = byId.get(info.id);
    if (!status) return [];
    const ready = !status.needsKey || status.hasKey;
    return [{ id: info.id, label: info.label, ready, browse: ready || PUBLIC_LIST.includes(info.id) }];
  });
}

/** Where the search opens: OpenRouter when it can be used, else the first that can. */
export function firstProvider(list: Searchable[]): ProviderId | null {
  const usable = list.filter((one) => one.ready);
  return (usable.find((one) => one.id === "openrouter") ?? usable[0] ?? list[0])?.id ?? null;
}

/** Makers whose models are worth showing first, so a long list opens on names a person knows. */
const KNOWN_MAKERS = new Set([
  "anthropic",
  "openai",
  "google",
  "deepseek",
  "mistralai",
  "meta-llama",
  "qwen",
  "x-ai",
  "cohere",
  "moonshotai",
  "z-ai",
  "nvidia",
]);

/**
 * The few models of one provider that a picker opens on, out of hundreds: the ones
 * the person chose or already uses (`keep`, in that order), then the free ones that
 * take tools with the longest reader first, then paid ones from well-known makers
 * that take tools. A kept name the list does not hold is left out; the caller keeps
 * it by name. Never more than `most`, never one twice.
 */
export function featuredModels(list: ModelInfo[], keep: string[], most: number): ModelInfo[] {
  const byId = new Map(list.map((model) => [model.id, model]));
  const out: ModelInfo[] = [];
  const seen = new Set<string>();
  const add = (model: ModelInfo | undefined) => {
    if (!model || seen.has(model.id) || out.length >= most) return;
    seen.add(model.id);
    out.push(model);
  };
  for (const id of keep) add(byId.get(id));
  const rank = (model: ModelInfo) => (model.tools === true ? 1 : 0);
  const free = list
    .filter((model) => model.free && model.tools !== false)
    .sort((a, b) => rank(b) - rank(a) || (b.context ?? 0) - (a.context ?? 0));
  for (const model of free) add(model);
  for (const model of list) {
    if (!model.free && model.tools === true && KNOWN_MAKERS.has(makerOf(model.id) ?? "")) add(model);
  }
  return out;
}

/** A model's name for a picker: OpenRouter puts the maker in front ("Qwen: Qwen3 Coder"), and the maker has its own mark. */
export function shortName(model: ModelInfo): string {
  const at = model.name.indexOf(": ");
  if (at <= 0 || at > 24) return model.name;
  const rest = model.name.slice(at + 2).trim();
  return rest || model.name;
}

/** Price, tools and size in one short line for a picker row: "Free · Tools · 262k". */
export function aboutWords(model: ModelInfo): string {
  const price = model.free
    ? "Free"
    : typeof model.inputPrice !== "number" || typeof model.outputPrice !== "number"
      ? "Paid, price not listed"
      : `${dollars(model.inputPrice)} in, ${dollars(model.outputPrice)} out`;
  const parts = [price, toolsWords(model)?.label, contextWords(model.context)];
  return parts.filter(Boolean).join(" · ");
}

/**
 * The providers whose model list the pickers should fetch: those the person gave a key,
 * which they chose to use, and not yet fetched. Programs and servers on this computer are
 * left to the settings page and the search.
 */
export function catalogsToFetch(statuses: ProviderStatus[], have: string[]): ProviderId[] {
  return readyProviders(statuses)
    .filter((one) => one.ready && !have.includes(one.id))
    .filter((one) => statuses.some((status) => status.id === one.id && status.needsKey && status.hasKey))
    .map((one) => one.id);
}

/** A maker whose models are in a list, for the chips that narrow it. */
export interface MakerChoice {
  maker: string;
  name: string;
  count: number;
}

/**
 * The makers in a long list, the one with most models first. A list with one maker has
 * nothing to choose between, so it gets none.
 */
export function makerChoices(list: ModelInfo[], most: number): MakerChoice[] {
  const counts = new Map<string, number>();
  for (const model of list) {
    const maker = makerOf(model.id);
    if (maker) counts.set(maker, (counts.get(maker) ?? 0) + 1);
  }
  if (counts.size < 2) return [];
  return [...counts]
    .map(([maker, count]) => ({ maker, name: makerName(maker), count }))
    .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name))
    .slice(0, most);
}
