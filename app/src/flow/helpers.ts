// What the canvas and the history show of the helpers a step started.

export type HelperState = "working" | "done" | "failed" | "stopped";

/** How many cards fit under a step. */
const CARDS = 3;

/** `running` says whether its step still is: a helper cannot outlast it. */
export function helperState(helper: { ok: boolean | null }, running: boolean): HelperState {
  if (helper.ok === null) return running ? "working" : "stopped";
  return helper.ok ? "done" : "failed";
}

/** The cards of a running step: those at work, then the ones that ended last,
 *  all in the order they started so that they do not change places. */
export function cardsFor<T extends { ok: boolean | null }>(helpers: T[]): { cards: T[]; more: number } {
  const working = helpers.filter((helper) => helper.ok === null);
  const ended = helpers.filter((helper) => helper.ok !== null).reverse();
  const shown = new Set([...working, ...ended].slice(0, CARDS));
  const cards = helpers.filter((helper) => shown.has(helper));
  return { cards, more: helpers.length - cards.length };
}

export function helperWords(helpers: { ok: boolean | null }[]): string {
  const failed = helpers.filter((helper) => helper.ok === false).length;
  const count = `${helpers.length} ${helpers.length === 1 ? "helper" : "helpers"}`;
  return failed > 0 ? `${count}, ${failed} failed` : count;
}

const ENDED: Record<Exclude<HelperState, "working">, string> = { done: "Done", failed: "Failed", stopped: "Stopped" };

/** The small line under a helper's name. */
export function helperLine(helper: { ok: boolean | null; doing: string }, running: boolean): string {
  const state = helperState(helper, running);
  return state === "working" ? helper.doing || "Starting" : ENDED[state];
}
