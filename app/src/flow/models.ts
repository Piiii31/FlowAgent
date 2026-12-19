// The models Claude Code offers, and what each one can do. Claude Code's model
// settings page is the source; an id not listed here can still be typed in.
// A model of another provider is written `provider:model` (see providers.ts).

import { providerInfo, splitModel } from "./providers";

export type Effort = "off" | "low" | "medium" | "high" | "xhigh" | "max";

export const EFFORT_NAMES: Record<Effort, string> = {
  off: "Off",
  low: "Low",
  medium: "Normal",
  high: "High",
  xhigh: "Extra high",
  max: "Max",
};

export interface ModelChoice {
  id: string;
  name: string;
  /** `newest` names move to new versions by themselves. */
  group: "newest" | "fixed";
  efforts: Effort[];
  auto: boolean;
}

/** Thinking cannot be turned off. */
const ALWAYS: Effort[] = ["low", "medium", "high", "xhigh", "max"];
const OPTIONAL: Effort[] = ["off", ...ALWAYS];
const NO_XHIGH: Effort[] = ["off", "low", "medium", "high", "max"];
/** No levels: thinking is as Claude sets it, or off. */
const NO_LEVELS: Effort[] = ["off"];

const model = (
  id: string,
  name: string,
  group: ModelChoice["group"],
  efforts: Effort[],
  auto = true,
): ModelChoice => ({ id, name, group, efforts, auto });

export const MODELS: ModelChoice[] = [
  model("fable", "Fable", "newest", ALWAYS),
  model("opus", "Opus", "newest", ALWAYS),
  model("sonnet", "Sonnet", "newest", ALWAYS),
  model("haiku", "Haiku", "newest", ALWAYS),
  model("claude-fable-5-2", "Fable 5.2", "fixed", ALWAYS),
  model("claude-fable-5-1", "Fable 5.1", "fixed", ALWAYS),
  model("claude-fable-5", "Fable 5", "fixed", ALWAYS),
  model("claude-opus-5-5", "Opus 5.5", "fixed", ALWAYS),
  model("claude-opus-5", "Opus 5", "fixed", OPTIONAL),
  model("claude-opus-4-8", "Opus 4.8", "fixed", OPTIONAL),
  model("claude-opus-4-7", "Opus 4.7", "fixed", OPTIONAL),
  model("claude-opus-4-6", "Opus 4.6", "fixed", NO_XHIGH),
  model("claude-sonnet-5-5", "Sonnet 5.5", "fixed", ALWAYS),
  model("claude-sonnet-5", "Sonnet 5", "fixed", OPTIONAL),
  model("claude-sonnet-4-6", "Sonnet 4.6", "fixed", NO_XHIGH),
  model("claude-sonnet-4-5", "Sonnet 4.5", "fixed", NO_LEVELS, false),
  model("claude-haiku-5-5", "Haiku 5.5", "fixed", ALWAYS),
  model("claude-haiku-4-5", "Haiku 4.5", "fixed", NO_LEVELS, false),
];

const known = (id: string) => MODELS.find((choice) => choice.id === id);

export type Family = "haiku" | "sonnet" | "opus" | "fable" | "default" | "other";

/** Which drawing a model gets. */
export function family(id: string | undefined): Family {
  if (!id) return "default";
  if (splitModel(id).provider !== "claude") return "other";
  return (["haiku", "sonnet", "opus", "fable"] as const).find((name) => id.includes(name)) ?? "other";
}

const ABOUT: Record<Family, string> = {
  haiku: "Quick and cheap, for simple steps",
  sonnet: "For everyday work",
  opus: "For hard problems, costs more",
  fable: "The most capable, costs the most",
  default: "Whatever Claude Code uses",
  other: "Typed in by hand",
};

/** The line under a model's name in a list. */
export function modelAbout(id: string | undefined): string {
  if (!id) return ABOUT.default;
  const { provider } = splitModel(id);
  if (provider !== "claude") return providerInfo(provider).about;
  const choice = known(id);
  if (!choice) return ABOUT.other;
  return choice.group === "fixed" ? "Stays on this version" : ABOUT[family(id)];
}

export function modelName(id: string | undefined): string {
  // A flow written by something that turned an empty choice into text has the word itself.
  if (!id || id === "null" || id === "undefined") return "Default model";
  // A step may ask for a role: the model is chosen on the computer that runs it.
  if (id === "strong" || id === "cheap") return `Your ${id} model`;
  const { provider, model } = splitModel(id);
  if (provider === "claude") return known(id)?.name ?? id;
  return model || `${providerInfo(provider).label}'s own default`;
}

/** Codex has three levels of thinking. The other providers have no setting for it. */
const CODEX: Effort[] = ["low", "medium", "high"];

/** The thinking levels to offer. With the default model, those the newest have. */
export function effortsFor(id: string | undefined): Effort[] {
  if (!id) return ALWAYS;
  const { provider } = splitModel(id);
  if (provider === "codex") return CODEX;
  if (provider !== "claude") return [];
  return known(id)?.efforts ?? OPTIONAL;
}

/** The effort if the model has it, so a change of model leaves nothing odd. */
export const validEffort = (id: string | undefined, effort: string | undefined) =>
  effortsFor(id).find((level) => level === effort);

export const supportsAuto = (id: string | undefined) =>
  id && splitModel(id).provider === "claude" ? (known(id)?.auto ?? true) : true;
