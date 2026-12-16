import { describe, expect, it } from "vitest";
import { appearance, DEFAULTS, rememberedAppearance, resolveTheme, withFolder } from "./settings";

describe("resolveTheme", () => {
  it("follows the system when asked to", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("keeps a chosen theme whatever the system says", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
});

describe("appearance", () => {
  it("turns the settings into what the page is marked with", () => {
    const chosen = { ...DEFAULTS, textSize: "large", spacing: "compact", reduceMotion: true } as const;
    expect(appearance(chosen, true)).toEqual({
      theme: "dark",
      text: "large",
      spacing: "compact",
      motion: "reduced",
    });
    expect(appearance(DEFAULTS, false)).toEqual({
      theme: "light",
      text: "normal",
      spacing: "comfortable",
      motion: "system",
    });
  });
});

describe("rememberedAppearance", () => {
  it("reads back what the last session used", () => {
    const saved = JSON.stringify({ theme: "dark", textSize: "small" });
    expect(rememberedAppearance(saved)).toMatchObject({ theme: "dark", textSize: "small" });
  });

  it("falls back to the defaults for nothing or nonsense", () => {
    expect(rememberedAppearance(null)).toEqual(DEFAULTS);
    expect(rememberedAppearance("{ nope")).toEqual(DEFAULTS);
    expect(rememberedAppearance("7")).toEqual(DEFAULTS);
  });
});

describe("the folder being worked in", () => {
  it("is kept, with the ones used before it, newest first", () => {
    const first = withFolder(DEFAULTS, "C:/one");
    const second = withFolder(first, "C:/two");
    const back = withFolder(second, "C:/one");

    expect(back.defaultFolder).toBe("C:/one");
    expect(back.recentFolders).toEqual(["C:/one", "C:/two"]);
  });

  it("keeps eight at most", () => {
    let settings = DEFAULTS;
    for (let i = 0; i < 12; i += 1) settings = withFolder(settings, `C:/${i}`);

    expect(settings.recentFolders).toHaveLength(8);
    expect(settings.recentFolders[0]).toBe("C:/11");
  });

  it("can be closed without forgetting the others", () => {
    const closed = withFolder(withFolder(DEFAULTS, "C:/one"), null);

    expect(closed.defaultFolder).toBeNull();
    expect(closed.recentFolders).toEqual(["C:/one"]);
  });
});

describe("the limits for a day and a month", () => {
  it("start out as none, as in Rust", () => {
    expect(DEFAULTS.dailyLimitUsd).toBeNull();
    expect(DEFAULTS.monthlyLimitUsd).toBeNull();
  });
});
