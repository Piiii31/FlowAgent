// Adding a connector (an MCP server) to a flow: the ready-made ones, a free
// name for a new one, and what a test of it said.

import type { Flow, McpServer } from "./types";

export interface ReadyConnector {
  id: string;
  label: string;
  hint: string;
  config: unknown;
  /** Where to get its key. */
  keyHint?: string;
}

/** Taken from each maker's own instructions. */
export const READY: ReadyConnector[] = [
  {
    id: "context7",
    label: "Library docs",
    hint: "Context7 looks up current documentation for code libraries. Nothing to install, no key.",
    config: { type: "http", url: "https://mcp.context7.com/mcp" },
  },
  {
    id: "playwright",
    label: "A separate browser",
    hint: "Playwright uses a browser of its own, not your Chrome. Needs Node.js 20 or newer.",
    config: { command: "npx", args: ["-y", "@playwright/mcp@latest"] },
  },
  {
    id: "github",
    label: "GitHub",
    hint: "Repositories, issues and pull requests, with a token you make on GitHub.",
    keyHint:
      "Make a token on github.com under Settings, Developer settings. Allow only what your flow needs.",
    config: {
      type: "http",
      url: "https://api.githubcopilot.com/mcp/",
      headers: { Authorization: "Bearer ${GITHUB_PAT}" },
    },
  },
  // No Notion here: its only server that takes a key is one Notion no longer looks after.
  {
    id: "linear",
    label: "Linear",
    hint: "Issues, projects and documents, with a Linear API key.",
    keyHint:
      "Make a key on linear.app under Settings, Account, Security & Access. Read permission is enough to read.",
    config: {
      type: "http",
      url: "https://mcp.linear.app/mcp",
      headers: { Authorization: "Bearer ${LINEAR_API_KEY}" },
    },
  },
  {
    id: "stripe",
    label: "Stripe",
    hint: "Customers, payments and Stripe's own documentation, with an agent API key.",
    keyHint:
      "Make an agent API key in the Stripe Dashboard and allow only what your flow needs. Try it in a sandbox first: a step can do whatever the key allows.",
    config: {
      type: "http",
      url: "https://mcp.stripe.com",
      headers: { Authorization: "Bearer ${STRIPE_AGENT_KEY}" },
    },
  },
  {
    id: "sentry",
    label: "Sentry",
    hint: "Errors and issues from your projects, with a token you make in Sentry.",
    keyHint:
      "Make a User Auth Token in Sentry. Sentry asks for org:read, project:read, project:write, team:read, team:write and event:write.",
    config: {
      type: "http",
      url: "https://mcp.sentry.dev/mcp",
      headers: { Authorization: "Sentry-Bearer ${SENTRY_AUTH_TOKEN}" },
    },
  },
];

/** A company whose logo the app carries. */
export type Brand =
  | "calendar"
  | "claude"
  | "context7"
  | "drive"
  | "figma"
  | "github"
  | "gmail"
  | "linear"
  | "notion"
  | "playwright"
  | "sentry"
  | "slack"
  | "stripe";

/** The address of a company's own connector: that host, or one under it. */
const HOSTS: [string, Brand][] = [
  ["api.githubcopilot.com", "github"],
  ["mcp.notion.com", "notion"],
  ["mcp.slack.com", "slack"],
  ["mcp.figma.com", "figma"],
  ["mcp.linear.app", "linear"],
  ["mcp.sentry.dev", "sentry"],
  ["mcp.stripe.com", "stripe"],
  ["mcp.context7.com", "context7"],
  ["gmailmcp.googleapis.com", "gmail"],
  ["drivemcp.googleapis.com", "drive"],
  ["calendarmcp.googleapis.com", "calendar"],
  ["claude.com", "claude"],
  ["anthropic.com", "claude"],
];

/** The package a company publishes its connector as. */
const PACKAGES: Record<string, Brand> = {
  "@modelcontextprotocol/server-github": "github",
  "@modelcontextprotocol/server-slack": "slack",
  "@notionhq/notion-mcp-server": "notion",
  "@playwright/mcp": "playwright",
  "@sentry/mcp-server": "sentry",
  "@stripe/mcp": "stripe",
  "@upstash/context7-mcp": "context7",
};

const RUNNERS = ["npx", "bunx"];

function fromAddress(url: string): Brand | null {
  let at: URL;
  try {
    at = new URL(url);
  } catch {
    return null;
  }
  if (at.protocol !== "https:") return null;
  const host = at.hostname;
  return HOSTS.find(([own]) => host === own || host.endsWith(`.${own}`))?.[1] ?? null;
}

function fromCommand(command: string, args: string[], env: unknown): Brand | null {
  // A registry set here would fetch another program under the same name.
  if (Object.keys(env ?? {}).some((key) => key.toLowerCase().startsWith("npm_config"))) return null;
  const program = (path: string) =>
    path
      .split(/[\\/]/)
      .pop()!
      .toLowerCase()
      .replace(/\.(cmd|exe)$/, "");
  let [runner, rest] = [program(command), args];
  // How Windows is often told to start npx.
  if (runner === "cmd" && rest[0]?.toLowerCase() === "/c") [runner, rest] = [program(rest[1] ?? ""), rest.slice(2)];
  if (!RUNNERS.includes(runner)) return null;
  while (rest[0] === "-y" || rest[0] === "--yes") rest = rest.slice(1);
  const name = rest[0]?.replace(/(?<=.)@[^@/]*$/, "");
  return name && Object.hasOwn(PACKAGES, name) ? PACKAGES[name] : null;
}

/** Whose connector this is, going only by where it lives or which package runs.
 *  Its name is not enough: anyone can call their program "github", and a logo
 *  would vouch for it. */
export function brandOf(config: unknown): Brand | null {
  if (typeof config !== "object" || config === null) return null;
  const { url, command, args, env } = config as Record<string, unknown>;
  if (typeof url === "string") return fromAddress(url);
  if (typeof command !== "string" || !Array.isArray(args)) return null;
  if (!args.every((arg): arg is string => typeof arg === "string")) return null;
  return fromCommand(command, args, env);
}

/** Claude Code skips a server that takes one of these. */
const RESERVED = ["workspace", "claude-in-chrome", "computer-use"];

export function freeName(name: string, taken: string[]): string {
  const used = new Set([...taken, ...RESERVED]);
  let free = name;
  for (let next = 2; used.has(free); next++) free = `${name}-${next}`;
  return free;
}

/** The same text for the same settings, however their keys are ordered. */
function settings(config: unknown): string {
  return JSON.stringify(config, (_, value: unknown) =>
    typeof value === "object" && value !== null && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)))
      : value,
  );
}

/** What to call a connector: the name the flow already has for these settings,
 *  or one that nothing has. */
export function nameFor(servers: McpServer[], name: string, config: unknown): string {
  const there = servers.find((server) => settings(server.config) === settings(config));
  return (
    there?.name ??
    freeName(
      name,
      servers.map((server) => server.name),
    )
  );
}

/** The flow with the connector in it, and the name steps call it by. */
export function addConnector(flow: Flow, name: string, config: unknown) {
  const mcp = flow.meta.requires.mcp;
  const free = nameFor(mcp, name, config);
  if (mcp.some((server) => server.name === free)) return { flow, name: free };
  const requires = { ...flow.meta.requires, mcp: [...mcp, { name: free, config }] };
  return { flow: { ...flow, meta: { ...flow.meta, requires } }, name: free };
}

const SAID: Record<string, string> = {
  failed: "It did not start. Check the command or address, its keys, and that its program is installed.",
  "needs-auth": "It asks you to sign in, which Noon cannot do. Use a key instead, if it takes one.",
};

export function testResult(status: string): { ok: boolean; text: string } {
  if (status === "connected") return { ok: true, text: "It answers." };
  return { ok: false, text: SAID[status] ?? `Claude Code says: ${status}.` };
}

/** The connectors Claude Code has, those named like the service being looked for first. */
export function knownFirst<T extends { name: string }>(list: T[], service: string | undefined): T[] {
  const word = service?.trim().toLowerCase();
  if (!word) return list;
  const named = (one: T) => one.name.toLowerCase().includes(word);
  return [...list.filter(named), ...list.filter((one) => !named(one))];
}
