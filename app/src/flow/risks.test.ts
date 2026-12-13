import { describe, expect, test } from "vitest";
import { risks } from "./risks";

describe("risks", () => {
  test("nothing to say about everyday steps", () => {
    expect(risks({ auto: [], browser: [] })).toEqual([]);
    expect(risks({ auto: [], browser: [] }, true)).toEqual([]);
  });

  test("names the Auto and browser steps", () => {
    expect(risks({ auto: ["a", "b"], browser: ["c"] })).toEqual([
      "Auto mode (a, b): Claude chooses its own tools there. It can do more than the flow lists.",
      "Your browser (c): it opens pages, clicks and types, signed in as you.",
    ]);
  });

  test("says that nobody watches a scheduled run", () => {
    expect(risks({ auto: ["a"], browser: [] }, true).at(-1)).toBe(
      "A scheduled run does this with nobody watching.",
    );
  });
});
