// The tools Noon can work with right now, for the sidebar: Claude Code always, and one more
// for every other company or program that has been set up and works. Nothing here holds a key.

import type { ProviderStatus } from "../api";
import { claudeNotice, type ClaudeStatus } from "./claude";
import { readyProviders } from "./health";
import { PROVIDERS, providerInfo, type ProviderId } from "./providers";

export interface ConnectedTool {
  id: ProviderId;
  label: string;
  tone: "good" | "off" | "checking";
  /** One plain sentence, for the list on hover and for a screen reader. */
  line: string;
}

export interface Connected {
  /** Every tool, Claude first. */
  tools: ConnectedTool[];
  /** The ones that fit in the sidebar. */
  shown: ConnectedTool[];
  /** How many more there are than fit. */
  more: number;
  /** All of it in words, for a screen reader. */
  summary: string;
  /** At least one tool works. */
  anyConnected: boolean;
}

/** Logos in the sidebar, the "+N" not counted. */
const FIT = 4;

const order = (id: string) => PROVIDERS.findIndex((info) => info.id === id);

export function connectedTools(
  claude: ClaudeStatus | null,
  claudeChosen: string | null,
  statuses: ProviderStatus[],
): Connected {
  const notice = claude && claudeNotice(claude, claudeChosen);
  const first: ConnectedTool = {
    id: "claude",
    label: "Claude Code",
    tone: !notice ? "checking" : notice.ok ? "good" : "off",
    line: !notice ? "Checking Claude Code…" : notice.ok ? "Claude Code connected" : notice.title,
  };
  const others = readyProviders(statuses)
    .sort((a, b) => order(a.id) - order(b.id))
    .map((status): ConnectedTool => {
      const label = providerInfo(status.id as ProviderId).label;
      return { id: status.id as ProviderId, label, tone: "good", line: `${label} connected` };
    });
  const tools = [first, ...others];
  const crowded = tools.length > FIT;
  return {
    tools,
    shown: crowded ? tools.slice(0, FIT - 1) : tools,
    more: crowded ? tools.length - (FIT - 1) : 0,
    summary: tools.map((tool) => (tool.line.endsWith("…") ? tool.line : `${tool.line}.`)).join(" "),
    anyConnected: tools.some((tool) => tool.tone === "good"),
  };
}
