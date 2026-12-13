// The boxes a flow is drawn between. They are on the canvas only: no flow file
// has them, and nothing can delete them or connect to them.

import { COLUMN, parseEdge } from "./graph";
import type { Graph } from "./types";

// `~` is not allowed in a step's name, so no step can be mistaken for these.
export const START = "~start";
export const NOTIFY = "~notify";

type Place = { x: number; y: number };

export function ends(
  graph: Graph,
  places: Record<string, Place>,
): { start: Place; notify: Place; edges: [string, string][] } | null {
  const ids = graph.nodes.map((node) => node.id);
  if (ids.length === 0) return null;

  const edges = graph.edges.map(parseEdge);
  const first = ids.filter((id) => !edges.some(([, to]) => to === id));
  const last = ids.filter((id) => !edges.some(([from]) => from === id));
  const level = (these: string[]) =>
    these.reduce((sum, id) => sum + places[id].y, 0) / these.length;
  const across = ids.map((id) => places[id].x);

  return {
    start: { x: Math.min(...across) - COLUMN, y: level(first) },
    notify: { x: Math.max(...across) + COLUMN, y: level(last) },
    edges: [
      ...first.map((id): [string, string] => [START, id]),
      ...last.map((id): [string, string] => [id, NOTIFY]),
    ],
  };
}
