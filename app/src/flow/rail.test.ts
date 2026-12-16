import { describe, expect, it } from "vitest";
import { choiceFrom, railCompact, railToggled } from "./rail";

describe("the menu at the side", () => {
  it("follows the width of the window until the person chooses", () => {
    expect(railCompact("auto", true)).toBe(true);
    expect(railCompact("auto", false)).toBe(false);
  });

  it("stays short when it was closed, however wide the window is", () => {
    expect(railCompact("closed", false)).toBe(true);
  });

  it("stays open when it was opened, even in a narrow window", () => {
    expect(railCompact("open", true)).toBe(false);
  });

  it("one press goes the other way from what is on screen", () => {
    expect(railToggled("auto", false)).toBe("closed");
    expect(railToggled("auto", true)).toBe("open");
    expect(railToggled("open", false)).toBe("closed");
    expect(railToggled("closed", false)).toBe("open");
  });

  it("reads what was kept, and ignores anything else", () => {
    expect(choiceFrom("open")).toBe("open");
    expect(choiceFrom("closed")).toBe("closed");
    expect(choiceFrom("auto")).toBe("auto");
    expect(choiceFrom("sideways")).toBe("auto");
    expect(choiceFrom(null)).toBe("auto");
  });
});
