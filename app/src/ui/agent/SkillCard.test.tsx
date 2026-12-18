import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { SkillNeed } from "../../flow/agent";
import { SkillCard, type SkillHand } from "./SkillCard";

const need: SkillNeed = { step: "draft", search: "read a pdf", repos: [] };

const hand = (reading: SkillHand["reading"]): SkillHand => ({
  search: { found: [], looking: [], looked: [], problems: [], cost: 0 },
  has: () => [],
  onLook: () => {},
  onChoose: () => {},
  reading,
});

const shown = (reading: SkillHand["reading"]) => renderToStaticMarkup(<SkillCard needs={[need]} hand={hand(reading)} />);

describe("who reads the skills, in the chat", () => {
  it("is said under the skills, with a way to change it, so it is not only a setting", () => {
    const html = shown({ model: "", onChange: () => {} });
    expect(html).toContain("Reads skills with");
    expect(html).toContain("Model for reading skills");
    expect(html).toContain("Automatic");
  });

  it("names the model chosen", () => {
    expect(shown({ model: "openrouter:qwen/qwen3-coder:free", onChange: () => {} })).toContain("qwen/qwen3-coder:free");
  });

  it("is left out where the panel cannot change it", () => {
    expect(shown(undefined)).not.toContain("Reads skills with");
  });
});
