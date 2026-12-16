// Programs from GitHub that a flow carries: how a plan offers them, and how a
// step's card says whether they can be used. Rust decides what is allowed; this
// only words it.

import type { PlanView, SetupLine, ToolCandidate, ToolState } from "../api";
import { bodyOf } from "./graph";
import type { Flow, FlowNode, Graph, ToolRef } from "./types";

export const toolKey = (pick: { step: string; id: string }) => `${pick.step}\n${pick.id}`;

const hasUnusual = (tool: ToolCandidate) => tool.setup.some((line) => line.judged === "unusual");

/** A tool whose setup is all of the usual kind starts ticked. One with a line
 *  that is not is a choice for the person to make. */
export const defaultToolTicks = (view: PlanView) =>
  new Set(view.tools.filter((tool) => !hasUnusual(tool)).map(toolKey));

/** What approving will add: step and tool id only. */
export const tickedTools = (view: PlanView, ticks: ReadonlySet<string>) =>
  view.tools.filter((tool) => ticks.has(toolKey(tool))).map(({ step, id }) => ({ step, id }));

/** Whether a ticked tool has a setup line that needs the person's agreement. */
export const unusualTicked = (view: PlanView, ticks: ReadonlySet<string>) =>
  view.tools.some((tool) => ticks.has(toolKey(tool)) && hasUnusual(tool));

export function setupWord(line: SetupLine): { word: string; tone: "ok" | "warn" | "bad" } {
  switch (line.judged) {
    case "usual":
      return { word: "A usual install step", tone: "ok" };
    case "unusual":
      return { word: `Unusual: ${line.why}`, tone: "warn" };
    case "refused":
      return { word: `Will not be run: ${line.why}`, tone: "bad" };
  }
}

export interface ProgramCard {
  name: string;
  repo: string;
  about: string;
  /** Not told yet: unknown. */
  installed: boolean | undefined;
  /** The variables it reads that have no value yet. */
  missing: string[];
  tone: "ok" | "bad" | "quiet";
  word: string;
}

/** A card for each program a step uses. Only an agent can use one. */
export function programCards(
  node: FlowNode,
  tools: readonly ToolRef[],
  states: readonly ToolState[] | undefined,
): ProgramCard[] {
  if (node.type !== "agent") return [];
  return (node.tools ?? []).map((name) => {
    const tool = tools.find((t) => t.name === name);
    const state = states?.find((s) => s.name === name);
    const missing = state?.installed ? state.env.filter((v) => !v.set).map((v) => v.name) : [];
    const base = { name, repo: tool?.repo ?? "", about: tool?.about ?? "", missing };
    if (!tool) return { ...base, installed: undefined, tone: "bad", word: "Not in this flow" };
    if (!state) return { ...base, installed: undefined, tone: "quiet", word: "Checking" };
    if (!state.installed) return { ...base, installed: false, tone: "bad", word: "Not installed" };
    if (missing.length > 0)
      return { ...base, installed: true, tone: "bad", word: `Needs ${missing.join(", ")}` };
    return { ...base, installed: true, tone: "ok", word: "Ready" };
  });
}

/** The tools of an opened flow that are not on this computer. */
export const missingTools = (flow: Flow, states: readonly ToolState[] | undefined): string[] =>
  (flow.meta.requires.tools ?? [])
    .filter((tool) => states?.some((s) => s.name === tool.name && !s.installed))
    .map((tool) => tool.name);

/** Why a tool cannot be added at all: one of its setup lines is never run. */
export function installBlock(setup: readonly SetupLine[]): string | null {
  const never = setup.find((line) => line.judged === "refused");
  return never ? `The setup line "${never.line}" will never be run: ${never.why}` : null;
}

/** Whether the person has to agree to a setup line before the tool is added. */
export const needsAgreement = (setup: readonly SetupLine[]) =>
  setup.some((line) => line.judged === "unusual");

const everyStep = (graph: Graph): FlowNode[] =>
  graph.nodes.flatMap((node) => {
    const inside = bodyOf(node);
    return inside ? [node, ...everyStep(inside)] : [node];
  });

/** What stops a run for want of a program: one that is not installed, or a
 *  value it reads that was never given. The step comes first and in quotes,
 *  which is how a line finds its step. Nothing is said until the programs have
 *  been looked at. */
export function toolProblems(flow: Flow, states: readonly ToolState[] | undefined): string[] {
  if (!states) return [];
  const lines: string[] = [];
  for (const node of everyStep(flow.graph)) {
    for (const card of programCards(node, flow.meta.requires.tools ?? [], states)) {
      if (card.installed === false) lines.push(`Step '${node.id}': the program ${card.name} is not installed.`);
      else if (card.missing.length > 0)
        lines.push(`Step '${node.id}': the program ${card.name} needs ${card.missing.join(", ")}.`);
    }
  }
  return lines;
}
