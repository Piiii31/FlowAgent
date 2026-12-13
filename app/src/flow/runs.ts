// Finding, choosing and naming the past runs shown on the Runs page.

import type { RunRecord } from "../api";

export type Which = "all" | "succeeded" | "failed" | "cancelled" | "scheduled";

/** What a run is called: the name the person gave it, else the flow's. */
export const runLabel = (run: RunRecord) => run.title?.trim() || run.flow;

const matches = (run: RunRecord, which: Which) =>
  which === "all" ? true : which === "scheduled" ? run.trigger === "scheduled" : run.status === which;

export function filterRuns(runs: RunRecord[], by: { text: string; status: Which }): RunRecord[] {
  const text = by.text.trim().toLowerCase();
  return runs.filter(
    (run) =>
      matches(run, by.status) &&
      (!text || [run.flow, run.title, run.note].some((words) => words?.toLowerCase().includes(text))),
  );
}

/** How many runs each chip would show. */
export function runCounts(runs: RunRecord[]): Record<Which, number> {
  const count = (which: Which) => runs.filter((run) => matches(run, which)).length;
  return {
    all: runs.length,
    succeeded: count("succeeded"),
    failed: count("failed"),
    cancelled: count("cancelled"),
    scheduled: count("scheduled"),
  };
}

/** The set with this id added, or taken away if it was there. The old set is left alone. */
export function toggled(chosen: ReadonlySet<string>, id: string): Set<string> {
  const next = new Set(chosen);
  if (!next.delete(id)) next.add(id);
  return next;
}

const DAY = 24 * 60 * 60;

/** A run that is still going cannot be deleted. One that never said it ended, and began a day ago, can. */
export const isLocked = (run: RunRecord, now: number) =>
  run.status === "running" && now / 1000 < run.started + DAY;
