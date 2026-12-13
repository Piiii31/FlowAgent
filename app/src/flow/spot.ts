// A step picked on the canvas: what it is joined to, and where its box goes.

import { below } from "./combine";
import { COLUMN, freeSpot, graphAt, layout, makeRoom, pinned, type Path } from "./graph";
import type { Flow } from "./types";
import { insertOn, wire } from "./wire";

type Place = { x: number; y: number };

export interface Spot {
  /** The step it is fed by. */
  after?: string;
  /** The step it feeds. With `after` too, it goes into the line between them. */
  before?: string;
  /** Where on the drawing a line was let go. */
  place?: Place;
}

/** Joins what `make` makes into the flow as `spot` asks. `places` says where every
 *  box goes, or is `null` when the drawing can arrange itself. */
export function put(
  flow: Flow,
  path: Path,
  spot: Spot,
  make: (flow: Flow, after: string | null) => { flow: Flow; id: string },
  moved: Map<string, Place>,
): { flow: Flow; id: string; places: Record<string, Place> | null } {
  const old = graphAt(flow, path);
  const made = make(flow, spot.after ?? null);
  let next = made.flow;
  if (spot.before)
    next = spot.after
      ? insertOn(next, path, spot.after, spot.before, made.id)
      : wire(next, path, made.id, spot.before);

  // Once someone has dragged a box, or asked for a place, theirs stay put.
  if (!spot.place && moved.size === 0) return { flow: next, id: made.id, places: null };

  const graph = graphAt(next, path);
  const added = graph.nodes.filter((n) => !old.nodes.some((was) => was.id === n.id));
  let places = pinned(old, moved);
  const wanted = spot.place
    ? // The box's left side, half way down, lands on the point.
      { x: spot.place.x, y: spot.place.y - 40 }
    : spot.before
      ? places[spot.before]
      : spot.after
        ? { x: places[spot.after].x + COLUMN, y: places[spot.after].y }
        : null;
  if (spot.before && !spot.place) places = makeRoom(places, old, spot.before);

  if (added.length === 1 && wanted) places[added[0].id] = freeSpot(places, wanted);
  else if (added.length > 0) {
    const arranged = layout(graph);
    const theirs = Object.fromEntries(added.map((n) => [n.id, arranged[n.id]]));
    places = { ...places, ...below(Object.values(places), theirs) };
  }
  return { flow: next, id: made.id, places };
}
