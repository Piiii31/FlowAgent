import { expect, test } from "vitest";
import { WORDS } from "./help";
import { STEP_NAMES } from "./labels";

test("the help explains the three words the app is built on, first", () => {
  expect(WORDS.slice(0, 3).map((w) => w.word)).toEqual(["Flow", "Step", "Skill"]);
});

test("every kind of step the canvas names is explained", () => {
  const explained = WORDS.map((w) => w.word);
  for (const name of Object.values(STEP_NAMES)) expect(explained).toContain(name);
});

test("every meaning is a whole sentence", () => {
  for (const { means } of WORDS) expect(means).toMatch(/^[A-Z].*\.$/);
});
test("apps are no longer explained, as they were removed", () => {
  expect(WORDS.map((w) => w.word)).not.toContain("App");
});
