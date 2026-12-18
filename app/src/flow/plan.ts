import { bodyOf } from "./graph";
// What the plan screen shows before approval, worked out from the planned flow.

import type { PlanView } from "../api";
import { EFFORT_NAMES, modelName, type Effort } from "./models";
import { risks } from "./risks";
import { defaultToolTicks } from "./tools";
import type { FlowNode, Graph, NodeType, StepMode } from "./types";

export interface PlanStep {
  id: string;
  type: NodeType;
  /** How many repeat steps are around it. */
  depth: number;
  /** Who does it and how, in words. */
  who: string;
  mode: StepMode;
  browser: boolean;
  /** It may start helper agents. */
  helpers: boolean;
  /** Skills already installed that the step uses. */
  skills: string[];
  connectors: string[];
}

const effortWord = (effort: string) =>
  (EFFORT_NAMES[effort as Effort] ?? effort).toLowerCase();

function who(node: FlowNode): string {
  const named = (model: string | undefined, effort: string | undefined) =>
    effort ? `${modelName(model)}, thinking ${effortWord(effort)}` : modelName(model);
  const list = (items: string[]) =>
    items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`;
  switch (node.type) {
    case "agent":
      return named(node.model, node.effort);
    case "debate":
      return list(
        node.participants.map((p) =>
          p.effort ? `${modelName(p.model)} (${effortWord(p.effort)})` : modelName(p.model),
        ),
      );
    case "split":
      return node.mode === "divide" ? named(node.model, node.effort) : "Same task to each";
    case "merge":
      return named(node.model, node.effort);
    case "loop":
      return `Up to ${node.max_iterations} rounds, until ${node.until}`;
    case "checkpoint":
      return "Waits for you";
    case "output":
      return "Shows the result";
    case "flow":
      return `A flow of ${node.body.nodes.length} ${node.body.nodes.length === 1 ? "step" : "steps"}`;
  }
}

/** Every step, those inside a repeat step right after it. */
export function planSteps(graph: Graph, depth = 0): PlanStep[] {
  return graph.nodes.flatMap((node) => {
    const agent = node.type === "agent" ? node : null;
    const row: PlanStep = {
      id: node.id,
      type: node.type,
      depth,
      who: who(node),
      mode: agent?.mode ?? "safe",
      browser: agent?.browser ?? false,
      helpers: agent?.helpers ?? false,
      skills:
        agent?.skills ??
        (node.type === "debate" ? [...new Set(node.participants.flatMap((p) => p.skills ?? []))] : []),
      connectors:
        agent?.mcp ??
        (node.type === "debate" ? [...new Set(node.participants.flatMap((p) => p.mcp ?? []))] : []),
    };
    const body = bodyOf(node);
    return body ? [row, ...planSteps(body, depth + 1)] : [row];
  });
}

export const pickKey = (pick: { step: string; id: string }) => `${pick.step}\n${pick.id}`;

const isRisky = (view: PlanView, id: string) =>
  view.skills.some((skill) => skill.id === id && skill.risky.length > 0);

/** Risky skills start unticked: installing one is a choice to make. */
export const defaultTicks = (view: PlanView) =>
  new Set(view.picks.filter((pick) => !isRisky(view, pick.id)).map(pickKey));

/** What approving will install: step and skill id only. */
export const ticked = (view: PlanView, ticks: ReadonlySet<string>) =>
  view.picks.filter((pick) => ticks.has(pickKey(pick))).map(({ step, id }) => ({ step, id }));

export const riskyTicked = (view: PlanView, ticks: ReadonlySet<string>) =>
  ticked(view, ticks).some((pick) => isRisky(view, pick.id));

/**
 * Why a plan has to be read before it is built, in a few words, or `null` when nothing in
 * it asks for a yes. "Build it now" goes ahead only on `null`: a problem, Auto mode, the
 * person's browser, a skill that runs commands or a program with an unusual setup line is
 * theirs to decide, so the plan stops on screen instead.
 */
export function needsReading(view: PlanView): string | null {
  if (view.problems.length > 0) return "The plan lists problems to read.";
  if (risks(view.description).length > 0) return "It uses Auto mode or your browser.";
  if (defaultTicks(view).size < view.picks.length) return "A skill that runs commands was found, and the choice is yours.";
  if (defaultToolTicks(view).size < view.tools.length) return "A program with an unusual setup line was found, and the choice is yours.";
  return null;
}
