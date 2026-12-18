// n8n workflows as the app gets them from Rust: each already a flow, with a report of
// what became of every node. Reading never runs anything and never carries a key.

import { addFlow } from "./combine";
import { allNodes } from "./graph";
import type { Flow } from "./types";

/** One node of the n8n file, by the name it had there, and what became of it. */
export interface N8nLine {
  node: string;
  note: string;
}

export interface N8nReport {
  /** Kept as a step, or as something the flow keeps. */
  carried: N8nLine[];
  /** Kept in intent, but said in words. */
  rewritten: N8nLine[];
  /** Not carried over, with the reason. */
  leftOut: N8nLine[];
  /** Things that are not about one node: a link that was cut, a merge that was added. */
  notes: string[];
  /** When n8n started the workflow by itself, in words. */
  schedule: string | null;
  /** How many keys were found in the file and left out. */
  keysRemoved: number;
  /** How many nodes the file had. */
  nodes: number;
}

/** A service that steps need a connector for. */
export interface N8nNeed {
  service: string;
  search: string;
  steps: string[];
}

export interface N8nImported {
  flow: Flow;
  report: N8nReport;
  needs: N8nNeed[];
  /** The workflow as plain text, for Claude to read. Keys and sample data are already gone. */
  digest: string;
}

/** What reading a drop or a paste gave. */
export interface N8nReading {
  workflows: N8nImported[];
  /** One line for each file that could not be read. */
  problems: string[];
}

/** All steps of a flow, those inside loops too. */
export const stepCount = (flow: Flow): number => allNodes(flow.graph).length;

/** Each service the workflows need, once, in the order they were first met. */
export function servicesOf(workflows: N8nImported[]): string[] {
  const seen = new Set<string>();
  const found: string[] = [];
  for (const need of workflows.flatMap((w) => w.needs)) {
    const key = need.service.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    found.push(need.service);
  }
  return found;
}

/** A list in words: all of it when short, else the first few and a count. */
function listed(names: string[], most: number): string {
  if (names.length <= most) {
    return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}` : (names[0] ?? "");
  }
  const rest = names.length - most;
  return `${names.slice(0, most).join(", ")} and ${rest} more`;
}

/**
 * The workflows as one flow, side by side, with nothing joined: every step and line of each
 * stays, and a step whose name is taken is renamed. Claude does the joining, when asked.
 */
export function mixFlows(workflows: N8nImported[]): Flow {
  if (workflows.length === 0) throw new Error("There is nothing to put together.");
  const [first, ...rest] = workflows.map((w) => w.flow);
  if (rest.length === 0) return first;
  let mixed = first;
  for (const other of rest) mixed = addFlow(mixed, other).flow;
  const names = workflows.map((w) => w.flow.meta.name);
  return {
    ...mixed,
    meta: {
      ...mixed.meta,
      name: listed(names, 2),
      description: `Put together from the n8n workflows ${listed(names, 5)}.`,
    },
    body: [
      `# ${listed(names, 2)}`,
      `Put together from ${workflows.length} n8n workflows. They sit side by side: draw the lines between them, or ask Claude to join them.`,
      ...workflows.map((w) => w.flow.body.trim()),
    ].join("\n\n"),
  };
}

/** What several workflows need, each service once, with the steps of all that use it. */
export function needsOf(workflows: N8nImported[]): N8nNeed[] {
  const found = new Map<string, N8nNeed>();
  for (const need of workflows.flatMap((workflow) => workflow.needs)) {
    const before = found.get(need.service);
    found.set(
      need.service,
      before ? { ...before, steps: [...new Set([...before.steps, ...need.steps])] } : { ...need },
    );
  }
  return [...found.values()];
}

/** One workflow as Claude is given it: the draft flow, and what it did in words. */
export interface N8nDraft {
  flow: Flow;
  digest: string;
}

/** What Claude is asked to do with the workflows that were read. */
export interface N8nJob {
  goal: "mix" | "upgrade";
  drafts: N8nDraft[];
  /** What the person typed about the result, if anything. */
  wish: string;
  /** The plain flow to open instead, when Claude cannot do it. */
  draft: Flow;
  names: string[];
}

/** Two or more workflows are mixed; one is improved. */
export function jobFor(workflows: N8nImported[], wish: string): N8nJob {
  return {
    goal: workflows.length > 1 ? "mix" : "upgrade",
    drafts: workflows.map(({ flow, digest }) => ({ flow, digest })),
    wish: wish.trim(),
    draft: mixFlows(workflows),
    names: workflows.map((w) => w.flow.meta.name),
  };
}

/** What the job is, in a line. */
export function jobDescription(job: N8nJob): string {
  return job.goal === "mix"
    ? `Mix the n8n workflows ${listed(job.names, 5)} into one flow.`
    : `Improve the n8n workflow ${job.names[0]}.`;
}

