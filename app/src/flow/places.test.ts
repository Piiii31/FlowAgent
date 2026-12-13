import { describe, expect, it } from "vitest";
import { readPlaces, writePlaces } from "./places";

const moved = new Map([["a", { x: 10, y: 20 }]]);

describe("where steps were dragged to", () => {
  it("comes back for the file it belongs to", () => {
    const kept = writePlaces(null, "one.md", moved);
    expect(readPlaces(kept, "one.md")).toEqual(moved);
    expect(readPlaces(kept, "two.md")).toEqual(new Map());
  });

  it("starts afresh when what was kept is damaged", () => {
    expect(readPlaces("{nonsense", "one.md")).toEqual(new Map());
    expect(readPlaces('{"one.md":{"a":"left"}}', "one.md")).toEqual(new Map());
    expect(readPlaces(writePlaces("[1]", "one.md", moved), "one.md")).toEqual(moved);
  });

  it("forgets a file once nothing in it is moved", () => {
    const kept = writePlaces(writePlaces(null, "one.md", moved), "one.md", new Map());
    expect(JSON.parse(kept)).toEqual({});
  });

  it("remembers the fifty files moved most recently", () => {
    let kept: string | null = null;
    for (let n = 0; n < 60; n++) kept = writePlaces(kept, `${n}.md`, moved);
    kept = writePlaces(kept, "10.md", moved);
    kept = writePlaces(kept, "new.md", moved);
    expect(Object.keys(JSON.parse(kept))).toHaveLength(50);
    expect(readPlaces(kept, "10.md")).toEqual(moved);
    expect(readPlaces(kept, "11.md")).toEqual(new Map());
  });
});
