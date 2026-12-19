// What is written on the board besides steps: notes, and named zones around steps. They are
// kept in the flow's file, are never run, and no step is shown them.

import type { Flow, Note, Zone } from "./types";

export const NOTE_SIZE: [number, number] = [220, 110];
/** Room round a zone's steps, and above them for its name. */
const EDGE = 20;
const HEAD = 36;

type Point = { x: number; y: number };
export type Box = Point & { width: number; height: number };

/** The flow with these notes and zones, and no list at all for an empty one. */
function withBoard(flow: Flow, notes: Note[], zones: Zone[]): Flow {
  const next: Flow = { ...flow };
  if (notes.length > 0) next.notes = notes;
  else delete next.notes;
  if (zones.length > 0) next.zones = zones;
  else delete next.zones;
  return next;
}

const notesOf = (flow: Flow) => flow.notes ?? [];
const zonesOf = (flow: Flow) => flow.zones ?? [];

export function addNote(flow: Flow, at: [number, number]): Flow {
  return withBoard(flow, [...notesOf(flow), { text: "", at }], zonesOf(flow));
}

export function changeNote(flow: Flow, index: number, patch: Partial<Note>): Flow {
  const notes = notesOf(flow).map((note, i) => (i === index ? { ...note, ...patch } : note));
  return withBoard(flow, notes, zonesOf(flow));
}

export function removeNotes(flow: Flow, indexes: number[]): Flow {
  const notes = notesOf(flow).filter((_, i) => !indexes.includes(i));
  return withBoard(flow, notes, zonesOf(flow));
}

/** Which note a box on the canvas is. A step cannot be taken for one: its name holds no colon. */
export const noteIndex = (id: string) => (id.startsWith("note:") ? Number(id.slice(5)) : null);

/** Where each note is drawn, given where the steps are. */
export function notePlaces(notes: Note[], places: Record<string, Point>, zones: Zone[] = []): Point[] {
  /** The height a note about `id` starts above: its own, or that of the highest step in its zone. */
  const highest = (id: string) => {
    const zone = zones.find((z) => z.steps.includes(id));
    return Math.min(places[id].y, ...(zone?.steps ?? []).flatMap((s) => (places[s] ? [places[s].y] : [])));
  };
  const all = Object.values(places);
  const left = Math.min(0, ...all.map((p) => p.x)) - NOTE_SIZE[0] - 48;
  const top = Math.min(0, ...all.map((p) => p.y));
  let loose = 0;
  /** How high the notes about each step reach so far. */
  const above: Record<string, number> = {};
  return notes.map((note) => {
    if (note.at) return { x: note.at[0], y: note.at[1] };
    const near = note.near ? places[note.near] : undefined;
    if (near) {
      const id = note.near!;
      // Above where the name of a zone round the step would be.
      above[id] = (above[id] ?? highest(id) - HEAD) - (note.size ?? NOTE_SIZE)[1] - 16;
      return { x: near.x, y: above[id] };
    }
    return { x: left, y: top + loose++ * (NOTE_SIZE[1] + 16) };
  });
}

/** A new zone round `steps`, taking them out of any other. */
export function addZone(flow: Flow, steps: string[]): Flow {
  const others = zonesOf(flow)
    .map((zone) => ({ ...zone, steps: zone.steps.filter((id) => !steps.includes(id)) }))
    .filter((zone) => zone.steps.length > 0);
  const taken = new Set(zonesOf(flow).map((zone) => zone.title));
  let number = 1;
  while (taken.has(`Zone ${number}`)) number++;
  return withBoard(flow, notesOf(flow), [...others, { title: `Zone ${number}`, steps }]);
}

export function changeZone(flow: Flow, index: number, patch: Partial<Zone>): Flow {
  const zones = zonesOf(flow).map((zone, i) => (i === index ? { ...zone, ...patch } : zone));
  return withBoard(flow, notesOf(flow), zones);
}

export function removeZone(flow: Flow, index: number): Flow {
  return withBoard(flow, notesOf(flow), zonesOf(flow).filter((_, i) => i !== index));
}

/** A step is gone: no zone holds it, and no note is about it. */
export function forgetStep(flow: Flow, id: string): Flow {
  const notes = notesOf(flow).map((note) => {
    if (note.near !== id) return note;
    const { near: _, ...rest } = note;
    return rest;
  });
  const zones = zonesOf(flow)
    .map((zone) => (zone.steps.includes(id) ? { ...zone, steps: zone.steps.filter((s) => s !== id) } : zone))
    .filter((zone) => zone.steps.length > 0);
  return withBoard(flow, notes, zones);
}

export function renameInBoard(flow: Flow, from: string, to: string): Flow {
  const notes = notesOf(flow).map((note) => (note.near === from ? { ...note, near: to } : note));
  const zones = zonesOf(flow).map((zone) => ({
    ...zone,
    steps: zone.steps.map((id) => (id === from ? to : id)),
  }));
  return withBoard(flow, notes, zones);
}

export function zoneRect(steps: string[], boxes: Record<string, Box>): Box | null {
  const inside = steps.flatMap((id) => (boxes[id] ? [boxes[id]] : []));
  if (inside.length === 0) return null;
  const x = Math.min(...inside.map((b) => b.x)) - EDGE;
  const y = Math.min(...inside.map((b) => b.y)) - HEAD;
  const right = Math.max(...inside.map((b) => b.x + b.width)) + EDGE;
  const bottom = Math.max(...inside.map((b) => b.y + b.height)) + EDGE;
  return { x, y, width: right - x, height: bottom - y };
}
