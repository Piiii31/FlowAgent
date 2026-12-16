import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import type { AgentNode } from "../flow/types";
import { StepGuards } from "./StepGuards";

const step: AgentNode = { id: "a", type: "agent", prompt: "work" };
const shown = (node: AgentNode) => renderToStaticMarkup(<StepGuards node={node} onPatch={() => {}} />);

describe("the guards of a step", () => {
  test("has a field for turns, for time and for tool calls", () => {
    const html = shown(step);
    expect(html).toContain("Most turns this step may take");
    expect(html).toContain("Time limit for this step, in minutes");
    expect(html).toContain("Most tool calls this step may make");
  });

  test("shows what is set", () => {
    const html = shown({ ...step, max_turns: 12, timeout_minutes: 10, max_tool_calls: 40 });
    expect(html).toContain('value="12"');
    expect(html).toContain('value="10"');
    expect(html).toContain('value="40"');
  });

  test("says that a step going round in circles is stopped whatever is set", () => {
    expect(shown(step)).toMatch(/same tool call 8 times in a row/);
  });
});
