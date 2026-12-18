import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import type { ChatItem } from "../flow/chat";
import { PermissionCard } from "./PermissionCard";

type Ask = Extract<ChatItem, { type: "ask" }>;

const plan = (patch: Partial<Ask> = {}): Ask => ({
  type: "ask",
  id: "a1",
  tool: "ExitPlanMode",
  input: { plan: "1. Write the file\n2. Run the tests" },
  summary: "",
  risky: false,
  answer: null,
  ...patch,
});

const draw = (ask: Ask, who = "Claude", goesOn = "") =>
  renderToStaticMarkup(<PermissionCard ask={ask} who={who} goesOn={goesOn} onAnswer={vi.fn()} />);

describe("a plan put to the person", () => {
  test("says who made it and has two clear ways to answer", () => {
    const html = draw(plan(), "OpenRouter");
    expect(html).toContain("OpenRouter has a plan");
    expect(html).toContain("Approve and go ahead");
    expect(html).toContain("Change the plan");
    expect(html).toContain("Write the file");
  });

  test("says what happens after the approval", () => {
    const html = draw(plan(), "Ollama", "It then works in Auto: it edits files here and asks before anything risky.");
    expect(html).toContain("It then works in Auto");
    expect(draw(plan())).not.toContain("It then works in Auto");
  });

  test("tells the person where to say what to change", () => {
    expect(draw(plan())).toContain("write what to change");
  });

  test("an answered plan is a line that opens to the plan", () => {
    const html = draw(plan({ answer: "allowed" }));
    expect(html).toContain("Allowed: the plan");
    expect(html).not.toContain("Approve and go ahead");
  });

  test("another question is worded for whoever asks it", () => {
    const write = plan({ tool: "Write", input: { file_path: "a.txt", content: "x" }, summary: "a.txt" });
    expect(draw(write, "Ollama")).toContain("Ollama wants to");
  });
});
