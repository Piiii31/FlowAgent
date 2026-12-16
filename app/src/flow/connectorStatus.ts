// Whether the connectors of a flow would answer: what each status is called,
// what of it stops a run, and how a step is given a connector or loses it.

import { bodyOf } from "./graph";
import type { Flow, FlowNode, Graph } from "./types";

export type Status =
  | "checking"
  | "connected"
  | "missing-key"
  | "needs-auth"
  | "failed"
  | "unchecked"
  | "unknown"
  | "app-removed";

export interface ConnectorState {
  status: Status;
  /** The names of the keys that are nowhere to be found. */
  missing: string[];
}

/** A word for each, shown with its picture: colour alone does not say it. */
export const SAYS: Record<Status, { word: string; tone: "ok" | "bad" | "quiet" }> = {
  checking: { word: "Checking", tone: "quiet" },
  connected: { word: "Connected", tone: "ok" },
  "missing-key": { word: "Missing key", tone: "bad" },
  "needs-auth": { word: "Needs sign-in", tone: "bad" },
  failed: { word: "Does not start", tone: "bad" },
  unchecked: { word: "Not checked", tone: "quiet" },
  unknown: { word: "Could not be checked", tone: "quiet" },
  "app-removed": { word: "App removed", tone: "bad" },
};

const HEARD: Record<string, Status> = {
  connected: "connected",
  "missing-key": "missing-key",
  "needs-auth": "needs-auth",
  failed: "failed",
  // It was asked and had not answered by the time Claude Code started.
  pending: "failed",
  unchecked: "unchecked",
  "app-removed": "app-removed",
};

export function fromReport(report: { status: string; missing: string[] }): ConnectorState {
  return { status: HEARD[report.status] ?? "unknown", missing: report.missing };
}

/** The connectors a step's card shows. */
export function usedBy(node: FlowNode): string[] {
  if (node.type === "agent") return node.mcp ?? [];
  if (node.type !== "debate") return [];
  return [...new Set(node.participants.flatMap((speaker) => speaker.mcp ?? []))];
}

const toggled = (names: string[], name: string, on: boolean) =>
  on ? [...new Set([...names, name])] : names.filter((other) => other !== name);

/** The change that gives a step a connector, or takes it away. A debate's
 *  speakers all get it, or all lose it. */
export function withConnector(node: FlowNode, name: string, on: boolean): Record<string, unknown> {
  if (node.type === "agent") {
    return { mcp: toggled(node.mcp ?? [], name, on) };
  }
  if (node.type !== "debate") return {};
  return {
    participants: node.participants.map(({ mcp, ...speaker }) => {
      const next = toggled(mcp ?? [], name, on);
      return next.length > 0 ? { ...speaker, mcp: next } : speaker;
    }),
  };
}

const everyStep = (graph: Graph): FlowNode[] =>
  graph.nodes.flatMap((node) => {
    const inside = bodyOf(node);
    return inside ? [node, ...everyStep(inside)] : [node];
  });

/** What to say about the connectors the steps use. A missing key stops a run.
 *  A check that failed can fail by chance, so that is only told. */
export function connectorProblems(flow: Flow, states: Record<string, ConnectorState | undefined>) {
  const blocking: string[] = [];
  const notes: string[] = [];
  for (const node of everyStep(flow.graph)) {
    for (const name of usedBy(node)) {
      const state = states[name];
      // The step comes first and in quotes, which is how a line finds its step.
      const step = `Step '${node.id}': ${name}`;
      if (state?.status === "missing-key")
        blocking.push(`${step} is missing a key (${state.missing.join(", ")}).`);
      if (state?.status === "app-removed")
        blocking.push(`${step} was one of your apps. Apps were removed in 0.2: take it out of the step, or use a connector.`);
      if (state?.status === "failed") notes.push(`${step} does not start.`);
      if (state?.status === "needs-auth") notes.push(`${step} needs sign-in.`);
    }
  }
  return { blocking, notes };
}
