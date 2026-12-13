import { describe, expect, it } from "vitest";
import type { Favorite } from "../api";
import { favoriteFor, isFavorite } from "./favorites";

const star = (id: string, name: string): Favorite => ({ id, name, description: "", steps: 1, saved: 0 });
const list = [star("weekly-update", "Weekly update"), star("hello", "Hello")];

describe("whether the open flow is a favorite", () => {
  it("knows a flow by its name", () => {
    expect(isFavorite(list, "Weekly update")).toBe(true);
    expect(isFavorite(list, "Other")).toBe(false);
    expect(isFavorite([], "Hello")).toBe(false);
  });

  it("treats names that make the same file name as the same flow", () => {
    expect(isFavorite(list, "weekly  UPDATE!")).toBe(true);
  });

  it("finds the favorite to take away", () => {
    expect(favoriteFor(list, "Hello")?.id).toBe("hello");
    expect(favoriteFor(list, "Nothing")).toBeUndefined();
  });
});
