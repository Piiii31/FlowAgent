import { describe, expect, it } from "vitest";
import { SPLASH_MIN_MS, splashDelay } from "./splash";

describe("how long the launch screen stays", () => {
  it("lets the animation play once, counted from when it first showed", () => {
    expect(splashDelay({ now: 1000, shownAt: 800, ready: true })).toBe(SPLASH_MIN_MS - 200);
    expect(splashDelay({ now: 300, shownAt: 100, ready: true })).toBe(SPLASH_MIN_MS - 200);
  });

  it("goes at once when it has already been there long enough", () => {
    expect(splashDelay({ now: 5000, shownAt: 800, ready: true })).toBe(0);
  });

  it("never waits more than the animation takes, even if it showed late", () => {
    expect(splashDelay({ now: 100, shownAt: 100, ready: true })).toBe(SPLASH_MIN_MS);
    expect(splashDelay({ now: 50, shownAt: 100, ready: true })).toBe(SPLASH_MIN_MS);
  });

  it("is only a still picture for someone who asked for less motion", () => {
    expect(splashDelay({ now: 200, shownAt: 100, ready: true, reduced: true })).toBe(0);
  });

  it("does not go before the app is ready", () => {
    expect(splashDelay({ now: 9000, shownAt: 0, ready: false })).toBeNull();
  });
});
