import { describe, expect, it } from "vitest";
import {
  addNote,
  addZone,
  changeNote,
  changeZone,
  forgetStep,
  NOTE_SIZE,
  notePlaces,
  removeNotes,
  removeZone,
  renameInBoard,
  zoneRect,
} from "./board";
import { emptyFlow, removeNode, renameNode } from "./graph";
import type { Flow } from "./types";

const flow = (patch: Partial<Flow> = {}): Flow => ({
  ...emptyFlow(),
  graph: {
    nodes: [
      { id: "a", type: "agent", prompt: "" },
      { id: "b", type: "agent", prompt: "" },
      { id: "c", type: "agent", prompt: "" },
    ],
    edges: ["a -> b", "b -> c"],
  },
  ...patch,
});

describe("notes on the board", () => {
  it("are added, changed and removed, several at once", () => {
    let f = addNote(flow(), [10, 20]);
    f = addNote(f, [30, 40]);
    f = addNote(f, [50, 60]);
    f = changeNote(f, 1, { text: "second", tone: "lime" });
    expect(f.notes).toEqual([
      { text: "", at: [10, 20] },
      { text: "second", at: [30, 40], tone: "lime" },
      { text: "", at: [50, 60] },
    ]);
    expect(removeNotes(f, [0, 2]).notes).toEqual([{ text: "second", at: [30, 40], tone: "lime" }]);
    // None left: the file has no list at all.
    expect(removeNotes(f, [0, 1, 2]).notes).toBeUndefined();
  });

  it("sit where they were put, or else by the step they are about, or else beside the flow", () => {
    const places = { a: { x: 0, y: 100 }, b: { x: 288, y: 100 } };
    const notes = [
      { text: "put", at: [5, 6] as [number, number] },
      { text: "about b", near: "b" },
      { text: "loose" },
      { text: "also loose", near: "gone" },
    ];
    const [put, aboutB, loose, also] = notePlaces(notes, places);
    expect(put).toEqual({ x: 5, y: 6 });
    expect(aboutB).toEqual({ x: 288, y: 100 - NOTE_SIZE[1] - 52 });
    expect(loose.x).toBeLessThan(0);
    expect(also.x).toBe(loose.x);
    expect(also.y).toBeGreaterThan(loose.y);
  });

  it("do not cover each other when two are about one step", () => {
    const [first, second] = notePlaces([{ text: "1", near: "a" }, { text: "2", near: "a" }], { a: { x: 0, y: 0 } });
    expect(second.y).toBeLessThanOrEqual(first.y - NOTE_SIZE[1]);
  });
});

describe("zones on the board", () => {
  it("keep their name clear of a note about a step low inside them", () => {
    const places = { a: { x: 0, y: 200 }, b: { x: 288, y: 0 } };
    const [note] = notePlaces([{ text: "why", near: "a" }], places, [{ title: "Both", steps: ["a", "b"] }]);
    expect(note.y + NOTE_SIZE[1]).toBeLessThan(0 - 36);
  });

  it("keep their name clear of a note about a step in them", () => {
    const [note] = notePlaces([{ text: "why", near: "a" }], { a: { x: 0, y: 0 } });
    const zone = zoneRect(["a"], { a: { x: 0, y: 0, width: 200, height: 80 } })!;
    expect(note.y + NOTE_SIZE[1]).toBeLessThan(zone.y);
  });

  it("hold each step once, and an empty one goes", () => {
    let f = addZone(flow(), ["a", "b"]);
    expect(f.zones).toEqual([{ title: "Zone 1", steps: ["a", "b"] }]);
    f = addZone(f, ["b", "c"]);
    expect(f.zones).toEqual([
      { title: "Zone 1", steps: ["a"] },
      { title: "Zone 2", steps: ["b", "c"] },
    ]);
    f = addZone(f, ["a"]);
    expect(f.zones!.map((z) => z.title)).toEqual(["Zone 2", "Zone 3"]);
    f = changeZone(f, 0, { title: "Build", tone: "rose" });
    expect(f.zones![0]).toEqual({ title: "Build", steps: ["b", "c"], tone: "rose" });
    expect(removeZone(removeZone(f, 0), 0).zones).toBeUndefined();
  });

  it("follow a step that is renamed or removed, and so do notes about it", () => {
    const start = flow({ notes: [{ text: "why", near: "b" }], zones: [{ title: "Mid", steps: ["b"] }] });
    expect(renameInBoard(start, "b", "middle").notes![0].near).toBe("middle");
    expect(renameNode(start, "b", "middle").zones![0].steps).toEqual(["middle"]);
    const without = removeNode(start, [], "b");
    expect(without.zones).toBeUndefined();
    expect(without.notes).toEqual([{ text: "why" }]);
    expect(forgetStep(start, "nobody")).toEqual(start);
  });

  it("is drawn round its steps with room for its name", () => {
    const boxes = { a: { x: 0, y: 0, width: 200, height: 80 }, b: { x: 288, y: 190, width: 200, height: 80 } };
    const rect = zoneRect(["a", "b", "gone"], boxes)!;
    expect(rect.x).toBeLessThan(0);
    expect(rect.y).toBeLessThan(-30);
    expect(rect.x + rect.width).toBeGreaterThan(488);
    expect(rect.y + rect.height).toBeGreaterThan(270);
    expect(zoneRect(["gone"], boxes)).toBeNull();
  });
});
