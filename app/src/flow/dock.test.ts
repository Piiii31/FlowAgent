import { describe, expect, it } from "vitest";
import { nudged, panelLimits, panelWidth, sideAfter, storedPanelWidth } from "./dock";

describe("how wide the panel at the right may be", () => {
  it("leaves the canvas its room beside the sidebar", () => {
    expect(panelLimits(1600, 288)).toEqual({ min: 300, max: 720 });
    // 1100 - 208 - 420 for the canvas.
    expect(panelLimits(1100, 208)).toEqual({ min: 300, max: 472 });
  });

  it("never goes under its own smallest width, however narrow the window", () => {
    expect(panelLimits(700, 208)).toEqual({ min: 300, max: 300 });
  });

  it("keeps a chosen width inside those limits", () => {
    expect(panelWidth(500, 1600, 288)).toBe(500);
    expect(panelWidth(50, 1600, 288)).toBe(300);
    expect(panelWidth(2000, 1600, 288)).toBe(720);
    expect(panelWidth(640, 1100, 208)).toBe(472);
  });

  it("leaves the width to the style sheet until one is chosen", () => {
    expect(panelWidth(null, 1600, 288)).toBe(null);
  });

  it("reads only a sensible number back from what was saved", () => {
    expect(storedPanelWidth("420")).toBe(420);
    expect(storedPanelWidth(null)).toBe(null);
    expect(storedPanelWidth("wide")).toBe(null);
    expect(storedPanelWidth("-4")).toBe(null);
  });

  it("moves by the keys: the left arrow widens a panel at the right", () => {
    const limits = { min: 300, max: 600 };
    expect(nudged(400, "ArrowLeft", limits)).toBe(416);
    expect(nudged(400, "ArrowRight", limits)).toBe(384);
    expect(nudged(400, "Home", limits)).toBe(600);
    expect(nudged(400, "End", limits)).toBe(300);
    expect(nudged(596, "ArrowLeft", limits)).toBe(600);
    expect(nudged(400, "a", limits)).toBe(null);
  });
});

describe("which part of the panel shows", () => {
  it("shows the step's settings when a step is chosen", () => {
    expect(sideAfter("agent", "write")).toBe("step");
    expect(sideAfter("run", "write")).toBe("step");
  });

  it("goes back to Agent when the step is let go of", () => {
    expect(sideAfter("step", null)).toBe("agent");
  });

  it("stays on the run settings when nothing is chosen", () => {
    expect(sideAfter("run", null)).toBe("run");
    expect(sideAfter("agent", null)).toBe("agent");
  });
});
