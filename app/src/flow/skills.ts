// What the screens need to know about skills that is not drawing.

import type { Candidate, InstalledSkill, StepSkills } from "../api";
import type { Flow, FlowNode, Graph } from "./types";

export const OFFICIAL = "anthropics/skills";

/** Searches to start from, for someone with nothing in mind yet. */
export const SUGGESTIONS = ["testing", "code review", "documents", "design", "writing"];

// GitHub owners have no dots, so "github.com/someone" is not owner/repo.
const NAME = /^[\w-]+\/[\w.-]+$/;
const ADDRESS =
  /^(?:https?:\/\/)?(?:www\.)?github\.com\/([\w-]+)\/([\w.-]+?)(?:\.git)?(?:[/?#].*)?$/i;

/** The repository someone typed or pasted, or null when it is something to search for. */
export function repoIn(text: string): string | null {
  const typed = text.trim();
  const address = typed.match(ADDRESS);
  if (address) return `${address[1]}/${address[2]}`;
  return NAME.test(typed) ? typed : null;
}

/** Whether Anthropic publishes this repository. */
export function isOfficial(repo: string): boolean {
  return repo.split("/")[0].toLowerCase() === "anthropics";
}

/** The skills a step has: its own, its speakers', or those of the steps inside it. */
export function stepSkills(node: FlowNode): string[] {
  switch (node.type) {
    case "agent":
      return node.skills ?? [];
    case "debate":
      return [...new Set(node.participants.flatMap((speaker) => speaker.skills ?? []))];
    case "loop":
    case "flow":
      return [...new Set(node.body.nodes.flatMap(stepSkills))];
    default:
      return [];
  }
}

export const takesSkills = (node: FlowNode): boolean => node.type === "agent" || node.type === "debate";

const added = (list: string[] | undefined, name: string): string[] =>
  list?.includes(name) ? list : [...(list ?? []), name];

/** The flow with the skill on the step of that id: on every speaker, for a debate. */
export function attachSkill(flow: Flow, step: string, name: string): Flow {
  const into = (graph: Graph): Graph => ({
    ...graph,
    nodes: graph.nodes.map((node): FlowNode => {
      if (node.type === "loop" || node.type === "flow") return { ...node, body: into(node.body) };
      if (node.id !== step) return node;
      if (node.type === "agent") return { ...node, skills: added(node.skills, name) };
      if (node.type !== "debate") return node;
      return {
        ...node,
        participants: node.participants.map((speaker) => ({ ...speaker, skills: added(speaker.skills, name) })),
      };
    }),
  });
  return { ...flow, graph: into(flow.graph) };
}

/** A skill that was read and judged good for a step, and why. */
export interface Suggestion {
  step: string;
  why: string;
  skill: Candidate;
}

/** What has been looked for and found for the flow that is open. */
export interface Finding {
  /** Steps being looked for now. */
  looking: string[];
  /** Steps that have been looked for, so "nothing found" can be said. */
  looked: string[];
  found: Suggestion[];
  problems: string[];
  /** What reading the skills has cost, in dollars. */
  cost: number;
}

export const NOT_LOOKING: Finding = { looking: [], looked: [], found: [], problems: [], cost: 0 };

export type FindingChange =
  | { type: "looking"; steps: string[] }
  | { type: "found"; steps: string[]; result: StepSkills }
  | { type: "failed"; steps: string[]; error: string }
  | { type: "forget" };

export function finding(now: Finding, change: FindingChange): Finding {
  if (change.type === "forget") return NOT_LOOKING;
  const others = (steps: string[]) => steps.filter((step) => !change.steps.includes(step));
  switch (change.type) {
    case "looking":
      return {
        ...now,
        looking: [...others(now.looking), ...change.steps],
        looked: others(now.looked),
        found: now.found.filter((one) => !change.steps.includes(one.step)),
        problems: [],
      };
    case "found": {
      const found = change.result.picks.flatMap((pick) => {
        const skill = change.result.candidates.find((candidate) => candidate.id === pick.id);
        return skill && change.steps.includes(pick.step) ? [{ step: pick.step, why: pick.why, skill }] : [];
      });
      return {
        looking: others(now.looking),
        looked: [...others(now.looked), ...change.steps],
        found: [...now.found.filter((one) => !change.steps.includes(one.step)), ...found],
        problems: [...now.problems, ...change.result.problems],
        cost: now.cost + change.result.cost_usd,
      };
    }
    case "failed":
      return { ...now, looking: others(now.looking), problems: [...now.problems, change.error] };
  }
}

/** What a step can be given: found for it, or for a step inside it, and not on it yet. */
export function suggestionsFor(search: Finding, node: FlowNode): Suggestion[] {
  const inside = (each: FlowNode): FlowNode[] =>
    each.type === "loop" || each.type === "flow" ? each.body.nodes.flatMap(inside) : [each];
  return inside(node).flatMap((step) => {
    const has = stepSkills(step);
    return search.found.filter((one) => one.step === step.id && !has.includes(one.skill.name));
  });
}

/** Whether a skill of this name is installed: this very one, or another. The
    first in the list is the one a run would use. */
export function alreadyHere(skill: Candidate, installed: InstalledSkill[]): "same" | "other" | null {
  const here = installed.find((one) => one.name === skill.name);
  if (!here) return null;
  return here.origin?.repo === skill.repo && here.origin.path === skill.path ? "same" : "other";
}
