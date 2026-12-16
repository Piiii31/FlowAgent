// What the Settings page says about a provider, in plain words.

import type { ModelTested, ProviderStatus } from "../api";
import { PROVIDERS, providerInfo, type ProviderId, type ProviderInfo } from "./providers";

/** How to get a program that FlowAgent starts. */
export const INSTALL: Partial<Record<ProviderId, string>> = {
  gemini: "npm install -g @google/gemini-cli",
  codex: "npm install -g @openai/codex",
};

/** The word to run once, in a terminal, to sign in. */
export const SIGN_IN_WITH: Partial<Record<ProviderId, string>> = {
  gemini: "gemini",
  codex: "codex",
};

export interface ProviderGroup {
  id: "program" | "local" | "cloud";
  title: string;
  /** What its members have in common, in a few words. */
  about: string;
  members: ProviderInfo[];
}

const others = PROVIDERS.filter((info) => info.id !== "claude");

/** The providers other than Claude, sorted by how a person sets them up. */
export const PROVIDER_GROUPS: ProviderGroup[] = [
  {
    id: "program",
    title: "Programs with their own sign-in",
    about: "Install once, sign in once",
    members: others.filter((info) => info.reach === "program"),
  },
  {
    id: "local",
    title: "On this computer",
    about: "Free, and nothing leaves your computer",
    members: others.filter((info) => info.local),
  },
  {
    id: "cloud",
    title: "With an API key",
    about: "Paste a key, pay by the token",
    members: others.filter((info) => info.reach === "server" && !info.local),
  },
];

export interface Readiness {
  tone: "good" | "warn" | "idle";
  word: string;
}

/** Whether a provider can be used now, and what is missing if not. */
export function readiness(info: ProviderInfo, status: ProviderStatus | undefined): Readiness {
  if (!status) return { tone: "idle", word: "Checking…" };
  if (info.reach === "program") {
    if (status.installed === false) return { tone: "warn", word: "Not installed" };
    if (status.signedIn === false) return { tone: "warn", word: "Not signed in yet" };
    return { tone: "good", word: "Ready" };
  }
  if (info.needsKey && !status.hasKey) return { tone: "warn", word: "Needs a key" };
  return { tone: "good", word: info.local ? "Ready to try" : "Ready" };
}

/** What using a provider costs the person. */
export function costWord(id: ProviderId): string {
  const info = providerInfo(id);
  if (info.local) return "Free, runs on this computer";
  if (info.reach === "program") return "Your own sign-in or key";
  return "Paid by the token";
}

/** What the canvas needs to know about a provider: can it be used, and if not, why. */
export interface ProviderUse {
  ready: boolean;
  word: string;
}

/** The state of each provider, by its name. */
export function usesOfProviders(statuses: ProviderStatus[]): Record<string, ProviderUse> {
  return Object.fromEntries(
    statuses.map((status) => {
      const { tone, word } = readiness(providerInfo(status.id as ProviderId), status);
      return [status.id, { ready: tone === "good", word }];
    }),
  );
}

/** One line on a provider, with what it costs when its description does not say. */
export function describeProvider(info: ProviderInfo): string {
  return info.local || info.reach === "program" ? info.about : `${info.about}. ${costWord(info.id)}`;
}

/** What a test of a model found, and whether that is good news. */
export function toolWords(skill: ModelTested["tools"]): { good: boolean; text: string } {
  switch (skill) {
    case "native":
      return { good: true, text: "It used the tool the proper way. It can work on this computer." };
    case "written":
      return {
        good: false,
        text: "It wrote its tool calls out as text. FlowAgent can read those, but it will fail more often than a model that calls tools properly.",
      };
    case "none":
      return {
        good: false,
        text: "It did not use the tool and only answered. It can answer questions, but it may not be able to do things on this computer.",
      };
  }
}
