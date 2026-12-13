import { describe, expect, it } from "vitest";
import { flagFrom } from "./stored";

describe("an on/off choice kept between runs", () => {
  it("reads what was written", () => {
    expect(flagFrom("true", false)).toBe(true);
    expect(flagFrom("false", true)).toBe(false);
  });

  it("falls back when nothing, or something else, was written", () => {
    expect(flagFrom(null, true)).toBe(true);
    expect(flagFrom(null, false)).toBe(false);
    expect(flagFrom("yes", true)).toBe(true);
    expect(flagFrom("", false)).toBe(false);
  });
});
