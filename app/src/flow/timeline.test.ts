import { describe, expect, it } from "vitest";
import { begin, record, redo, undo } from "./timeline";

describe("going back and forward", () => {
  it("undo returns the earlier value, redo the later one", () => {
    const line = record(begin("a"), "b");
    expect(undo(line).present).toBe("a");
    expect(redo(undo(line)).present).toBe("b");
  });

  it("does nothing at either end", () => {
    expect(undo(begin("a")).present).toBe("a");
    expect(redo(begin("a")).present).toBe("a");
  });

  it("forgets what was undone once something new is done", () => {
    const line = record(undo(record(begin("a"), "b")), "c");
    expect(redo(line).present).toBe("c");
    expect(line.future).toEqual([]);
    expect(undo(line).present).toBe("a");
  });

  it("makes one step of quick edits to the same thing", () => {
    let line = record(begin(""), "h", "prompt", 1000);
    line = record(line, "he", "prompt", 1900);
    line = record(line, "hel", "prompt", 2800);
    expect(undo(line).present).toBe("");
  });

  it("starts a new step after a pause, or for something else", () => {
    const typed = record(begin(""), "h", "prompt", 1000);
    expect(undo(record(typed, "hi", "prompt", 2001)).present).toBe("h");
    expect(undo(record(typed, "hi", "name", 1500)).present).toBe("h");
    expect(undo(record(record(begin(""), "a"), "b")).present).toBe("a");
  });

  it("does not run edits together across an undo", () => {
    const typed = record(record(begin(""), "a", "prompt", 1000), "b", "name", 1100);
    const line = record(undo(typed), "c", "prompt", 1200);
    expect(undo(line).present).toBe("a");
  });

  it("keeps no more than a hundred steps", () => {
    let line = begin(0);
    for (let n = 1; n <= 150; n++) line = record(line, n);
    expect(line.past).toHaveLength(100);
    expect(line.past[0]).toBe(50);
  });
});
