// Step cards that a flow carries. A card is plain data: words, a colour and a few
// lines to draw. It changes how a step looks and what a new step from it starts
// with; what a step does when it runs is decided by the step's own settings.
//
// The rules here are the same as the ones in flow-core. The window checks again
// because a flow can come from anywhere, and a picture is never drawn from text
// that has not passed.

import { allIds, edge, freeId, graphAt, withGraph, type Path } from "./graph";
import { ask } from "./presets";
import type { Flow, FlowNode, StepStyle, StyleGroup, StyleTone } from "./types";

export const MAX_STYLES = 24;
const MAX_ICON_PATHS = 6;
const MAX_ICON_PATH = 600;
/** Only the letters of SVG path data, so nothing else can ride along in a picture. */
const DRAWN = /^[MmLlHhVvCcSsQqTtAaZz0-9 .,+eE-]+$/;

/** Whether one line of a picture may be drawn. */
export const drawable = (line: unknown): line is string =>
  typeof line === "string" &&
  line.trim().length > 0 &&
  line.trim().length <= MAX_ICON_PATH &&
  /^[Mm]/.test(line.trim()) &&
  DRAWN.test(line.trim());

/** The lines to draw for a card, or none if any of them may not be. */
export function iconOf(style: StepStyle | null | undefined): string[] | null {
  const lines = style?.icon;
  if (!Array.isArray(lines) || lines.length < 1 || lines.length > MAX_ICON_PATHS) return null;
  return lines.every(drawable) ? lines.map((line) => line.trim()) : null;
}

export const groupOf = (style: StepStyle): StyleGroup =>
  style.group === "tools" || style.group === "flow" ? style.group : "ai";
export const toneOf = (style: StepStyle): StyleTone =>
  style.tone === "lime" || style.tone === "amber" ? style.tone : "rose";

/** Whether two cards say the same, whatever name each is kept under. */
export function sameCard(a: StepStyle, b: StepStyle): boolean {
  const flat = (s: StepStyle) =>
    JSON.stringify([
      s.name,
      s.about ?? "",
      s.group ?? "ai",
      s.tone ?? "rose",
      s.icon,
      s.prompt ?? "",
      s.model ?? null,
      s.effort ?? null,
      s.skills ?? [],
    ]);
  return flat(a) === flat(b);
}

/** The card a step was made from, when the flow carries it. */
export function styleOf(node: FlowNode, styles: Record<string, StepStyle> | undefined): StepStyle | null {
  if (node.type !== "agent" || !node.style) return null;
  const card = styles?.[node.style];
  return card && typeof card.name === "string" ? card : null;
}

/** The cards a flow carries that the person does not keep yet. */
export function newCards(
  carried: Record<string, StepStyle> | undefined,
  kept: Record<string, StepStyle>,
): [string, StepStyle][] {
  const mine = Object.values(kept);
  return Object.entries(carried ?? {}).filter(
    ([, card]) => iconOf(card) !== null && !mine.some((have) => sameCard(have, card)),
  );
}

/** A name for a card in a flow: the wanted one, or that with a number. */
export const freeKey = (taken: Record<string, unknown>, wanted: string) =>
  freeId(new Set(Object.keys(taken)), wanted);

const HAS_PREVIOUS = /\{\{\s*previous\s*\}\}/;
const EACH_PREVIOUS = /\{\{\s*previous\s*\}\}/g;

/** Adds a step made from a card, fed by `selected` when that is a step of this
 *  graph. The flow comes to carry the card, once: a card it already carries with
 *  the same words and picture is used again, not copied. */
export function addStyled(
  flow: Flow,
  path: Path,
  wanted: string,
  style: StepStyle,
  selected: string | null,
  model = "sonnet",
): { flow: Flow; id: string } {
  const own = flow.meta.styles ?? {};
  const known = Object.entries(own).find(([, card]) => sameCard(card, style));
  const key = known ? known[0] : freeKey(own, wanted);
  const before = graphAt(flow, path).nodes.some((node) => node.id === selected) ? selected : null;

  let next: Flow = flow;
  const starts = style.prompt ?? "";
  let prompt: string;
  if (HAS_PREVIOUS.test(starts)) {
    let made = before ? `{{${before}.output}}` : "";
    if (!before) {
      const asked = ask(next, "work", "What should it work on?");
      next = asked.flow;
      made = asked.piece;
    }
    prompt = starts.replace(EACH_PREVIOUS, () => made);
  } else {
    prompt = starts || (before ? `Work with this:\n\n{{${before}.output}}` : "");
  }

  const taken = new Set([...allIds(next.graph), "inputs"]);
  const id = freeId(taken, wanted);
  const node: FlowNode = {
    id,
    type: "agent",
    prompt,
    style: key,
    model: style.model ?? model,
    ...(style.effort && { effort: style.effort }),
    ...(style.skills && style.skills.length > 0 && { skills: [...style.skills] }),
  };
  const styles = known ? own : { ...own, [key]: style };
  return {
    id,
    flow: withGraph({ ...next, meta: { ...next.meta, styles } }, path, (graph) => ({
      nodes: [...graph.nodes, node],
      edges: before ? [...graph.edges, edge(before, id)] : graph.edges,
    })),
  };
}
