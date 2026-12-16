// What the result panel needs to know about a run and the flow it ran.

import { money } from "./form";
import { parseEdge } from "./graph";
import type { RunState, RunStatus } from "./runState";
import type { Graph } from "./types";

/** The steps whose answer nothing else reads: the ones with no connection out. */
export function finalSteps(graph: Graph): string[] {
  const feeding = new Set(graph.edges.map((text) => parseEdge(text)[0]));
  return graph.nodes.map((node) => node.id).filter((id) => !feeding.has(id));
}

export type Fix = "settings" | "login" | "limit" | "retry" | "token" | "provider" | "program";

const KNOWN: [RegExp, Fix, string][] = [
  [/could not find `claude`|could not start claude/i, "settings", "Claude Code could not be started."],
  [/\/login|not logged in|invalid api key|authentication_error/i, "login", "Claude Code is not signed in."],
  [/over its budget|budget is used up/i, "limit", "The spending limit was reached."],
  [/claude took longer than/i, "retry", "Claude took too long and was stopped."],
  [/ended without a result/i, "retry", "Claude stopped without an answer."],
  [/overloaded|rate.?limit|API Error: (429|5\d\d)/i, "retry", "Claude is busy, or a usage limit was reached."],
  [/GitHub's limit for requests/i, "token", "GitHub's limit for requests is used up."],
  [
    /no API key for|refused the key|could not reach the server|(Gemini|Codex) CLI is not installed/i,
    "provider",
    "The model for this step is not ready.",
  ],
  [/uses the tool `[^`]+`, which is not installed/i, "program", "A program from GitHub is not installed yet."],
];

/** A failure in plain words, and what can be done about it. */
export function explain(message: string): { title: string; fix?: Fix } {
  const found = KNOWN.find(([pattern]) => pattern.test(message));
  return found ? { title: found[2], fix: found[1] } : { title: message };
}

const OVER = ["done", "skipped", "failed", "stopped"];

/** "Step 2 of 4": the one being worked on, counting only the flow's own steps. */
export function progress(run: RunState, steps: string[]): { at: number; of: number } {
  const over = steps.filter((id) => OVER.includes(run.nodes[id]?.status)).length;
  return { at: Math.min(over + 1, steps.length), of: steps.length };
}

/** What to tell someone who looked away, or nothing. A run they stopped is no news. */
export function endNotice(
  before: RunStatus | undefined,
  run: RunState | null,
  name: string,
): string | null {
  if (before !== "running" || !run) return null;
  if (run.status !== "succeeded" && run.status !== "failed") return null;
  const word = run.status === "succeeded" ? "finished" : "failed";
  return `${name}: ${word}, ${money(run.cost)}`;
}

/**
 * Where a failed or stopped run can be continued: the step a limit cut off (it kept its
 * conversation, so nothing it did is done again), else after the steps that finished.
 */
export function continueStep(
  run: RunState,
  steps: { id: string; type: string }[],
): { step: string; limit: boolean } | null {
  if (run.status !== "failed" && run.status !== "cancelled") return null;
  const cut = steps.find(({ id }) => run.nodes[id]?.limited && run.nodes[id]?.status !== "done");
  if (cut) return { step: cut.id, limit: true };
  const step = resumeFrom(
    steps.map(({ id, type }) => ({
      id,
      status: run.nodes[id]?.status,
      keepable: type !== "checkpoint",
    })),
  );
  return step ? { step, limit: false } : null;
}

/**
 * What to say when a step first runs into a limit and waits for a choice, or nothing.
 * `before` is how many limits were waiting a moment ago.
 */
export function limitNotice(
  before: number,
  run: RunState | null,
  name: string,
): { kind: "failed"; title: string; text: string } | null {
  if (!run || before > 0 || run.limits.length === 0) return null;
  if (run.limits[0].spend)
    return {
      kind: "failed",
      title: `${name} reached its spending limit`,
      text: "It is waiting for you, and nothing is lost. Open the run to allow more, use a cheaper model, or stop.",
    };
  return {
    kind: "failed",
    title: `${name} reached a limit`,
    text: "It is waiting for you, and nothing is lost. Open the run to wait, switch account, or carry on.",
  };
}

/** What the notice at the top of the window says when a run ends, or nothing. */
export function runNotice(
  before: RunStatus | undefined,
  run: RunState | null,
  name: string,
): { kind: "done" | "failed"; title: string; text: string } | null {
  if (before !== "running" || !run) return null;
  if (run.status === "succeeded") {
    return { kind: "done", title: `${name} finished`, text: `It cost ${money(run.cost)}.` };
  }
  if (run.status === "failed") {
    return {
      kind: "failed",
      title: `${name} failed`,
      text: `Open the run to see what went wrong. It cost ${money(run.cost)}.`,
    };
  }
  return null;
}

/** The step a failed or stopped run can be picked up from: the one that failed,
 *  or else the first one still to do. `null` when nothing before it could be
 *  kept (a pause is never kept: `keepable` is false for it), or nothing is left. */
export function resumeFrom(
  steps: { id: string; status?: string; keepable?: boolean }[],
): string | null {
  if (!steps.some((step) => step.status === "done" && step.keepable !== false)) return null;
  // The last one: a step inside a Repeat fails before the Repeat does.
  const failed = steps.findLast((step) => step.status === "failed");
  const next = failed ?? steps.find((step) => step.status !== "done" && step.status !== "skipped");
  return next?.id ?? null;
}
