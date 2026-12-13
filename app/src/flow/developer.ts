// Words and text for what a flow holds underneath: its servers and its command.

import { appOf } from "./appUse";
import type { Flow } from "./types";

/** What an MCP server is, from its settings: what it runs or calls, and what it
 *  reads from this computer's environment. */
export function serverSummary(config: unknown): { does: string; env: string[] } {
  const entry = (typeof config === "object" && config !== null ? config : {}) as {
    command?: unknown;
    args?: unknown;
    url?: unknown;
  };
  if (appOf(config))
    return { does: "One of your apps, answered by FlowAgent on this computer", env: [] };
  const args = Array.isArray(entry.args) ? entry.args.map(String) : [];
  const does =
    typeof entry.command === "string" && entry.command
      ? `Runs ${[entry.command, ...args].join(" ")}`
      : typeof entry.url === "string" && entry.url
        ? `Sends to ${entry.url}`
        : "Not set up yet";
  // The same `${NAME}` and `${NAME:-default}` that the import screen lists.
  const placeholders = [...(JSON.stringify(config) ?? "").matchAll(/\$\{([^}]*)\}/g)];
  const env = [...new Set(placeholders.map(([, inside]) => inside.split(":-")[0]))].sort();
  return { does, env };
}

const quoted = (text: string) => `"${text.replaceAll('"', '\\"')}"`;

/** The line that runs a saved flow from a terminal. */
export function terminalCommand(path: string | null, folder: string, flow: Flow): string | null {
  // Only FlowAgent itself can answer for an app.
  if (!path || flow.meta.requires.mcp.some((server) => appOf(server.config))) return null;
  const asked = Object.entries(flow.meta.inputs ?? {})
    .filter(([, spec]) => spec.required && spec.default === undefined)
    .map(([name]) => `--input ${name}="..."`);
  const workdir = folder ? [`--workdir ${quoted(folder)}`] : [];
  return ["flowagent run", quoted(path), ...workdir, ...asked].join(" ");
}
