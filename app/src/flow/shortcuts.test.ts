import { describe, expect, it } from "vitest";
import { shortcut, SHORTCUTS } from "./shortcuts";

const press = (key: string, with_: { ctrlKey?: boolean; metaKey?: boolean; shiftKey?: boolean } = {}) => ({
  key,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  ...with_,
});
const ctrl = { ctrlKey: true };

describe("keys that do something", () => {
  it("knows each one, with Ctrl or the Mac key", () => {
    expect(shortcut(press("n", ctrl), false)).toBe("new");
    expect(shortcut(press("o", ctrl), false)).toBe("open");
    expect(shortcut(press("s", ctrl), false)).toBe("save");
    expect(shortcut(press("s", { metaKey: true }), false)).toBe("save");
    expect(shortcut(press("z", ctrl), false)).toBe("undo");
    expect(shortcut(press("y", ctrl), false)).toBe("redo");
    expect(shortcut(press("Z", { ctrlKey: true, shiftKey: true }), false)).toBe("redo");
    expect(shortcut(press("Enter", ctrl), false)).toBe("run");
    expect(shortcut(press(",", ctrl), false)).toBe("settings");
    expect(shortcut(press("k", ctrl), true)).toBe("find");
    expect(shortcut(press("k", { metaKey: true }), false)).toBe("find");
    expect(shortcut(press("?", { shiftKey: true }), false)).toBe("help");
    expect(shortcut(press("F1"), false)).toBe("help");
    expect(shortcut(press("a", ctrl), false)).toBe("all");
    expect(shortcut(press("e", ctrl), false)).toBe("edit");
    expect(shortcut(press("A", { metaKey: true }), false)).toBe("all");
  });

  it("leaves undo, redo and the question mark to a text field", () => {
    expect(shortcut(press("z", ctrl), true)).toBeNull();
    expect(shortcut(press("y", ctrl), true)).toBeNull();
    expect(shortcut(press("Z", { ctrlKey: true, shiftKey: true }), true)).toBeNull();
    expect(shortcut(press("?", { shiftKey: true }), true)).toBeNull();
    expect(shortcut(press("a", ctrl), true)).toBeNull();
    expect(shortcut(press("s", ctrl), true)).toBe("save");
    expect(shortcut(press("F1"), true)).toBe("help");
  });

  it("ignores ordinary typing and other combinations", () => {
    expect(shortcut(press("s"), false)).toBeNull();
    expect(shortcut(press("Enter"), false)).toBeNull();
    expect(shortcut(press("c", ctrl), false)).toBeNull();
    expect(shortcut(press("S", { ctrlKey: true, shiftKey: true }), false)).toBeNull();
  });
});

describe("the list the help shows", () => {
  /** "Ctrl+Shift+Z" or "F1", as the keys a browser would report. */
  const keys = (combination: string) => {
    const parts = combination.split("+");
    const key = parts.pop()!;
    return press(key, { ctrlKey: parts.includes("Ctrl"), shiftKey: parts.includes("Shift") || key === "?" });
  };

  it("names every action once", () => {
    expect(SHORTCUTS.map((s) => s.name).sort()).toEqual(
      ["all", "edit", "find", "help", "new", "open", "redo", "run", "save", "settings", "undo"],
    );
  });

  it("lists only keys that really do what it says", () => {
    for (const { name, keys: listed } of SHORTCUTS)
      for (const combination of listed) expect([combination, shortcut(keys(combination), false)]).toEqual([combination, name]);
  });
});