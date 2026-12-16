import { describe, expect, it } from "vitest";
import type { PlanView, SetupLine, ToolCandidate, ToolState } from "../api";
import {
  defaultToolTicks,
  installBlock,
  missingTools,
  needsAgreement,
  programCards,
  setupWord,
  tickedTools,
  toolKey,
  toolProblems,
  unusualTicked,
} from "./tools";
import type { AgentNode, Flow } from "./types";

const line = (text: string, judged: SetupLine["judged"] = "usual", why = ""): SetupLine => ({
  line: text,
  judged,
  why,
});

function candidate(id: string, setup: SetupLine[], step = "a"): ToolCandidate {
  return {
    id,
    step,
    tool: { name: id.split("/")[1], repo: id, ref: "0".repeat(40), run: "python find.py", env: ["KEY"] },
    setup,
    stars: 5,
    pushed: "2026-12-01",
    files: 4,
    bytes: 100,
    why: "fits",
    needs: [],
    warnings: [],
    readme: "# hi",
  };
}

const view = (tools: ToolCandidate[]) => ({ tools }) as unknown as PlanView;

const agent = (tools: string[]): AgentNode => ({ id: "a", type: "agent", prompt: "x", tools });

function flowWith(tools: string[]): Flow {
  return {
    meta: {
      flowagent: 1,
      name: "f",
      description: "",
      requires: {
        skills: [],
        mcp: [],
        tools: [
          { name: "lead-finder", repo: "o/lead-finder", ref: "0".repeat(40), run: "python find.py", env: ["KEY"] },
          { name: "other", repo: "o/other", ref: "1".repeat(40), run: "python o.py" },
        ],
      },
    },
    body: "",
    graph: { nodes: [agent(tools)], edges: [] },
  };
}

const state = (name: string, installed: boolean, set = false): ToolState => ({
  name,
  installed,
  env: [{ name: "KEY", set }],
});

describe("choosing tools in a plan", () => {
  it("ticks the ordinary ones and leaves an unusual one for the person to choose", () => {
    const plain = candidate("o/plain", [line("pip install -r requirements.txt")]);
    const odd = candidate("o/odd", [line("pip install", "usual"), line("npm run postinstall", "unusual", "runs a script")]);
    const ticks = defaultToolTicks(view([plain, odd]));
    expect(ticks.has(toolKey({ step: "a", id: "o/plain" }))).toBe(true);
    expect(ticks.has(toolKey({ step: "a", id: "o/odd" }))).toBe(false);
  });

  it("hands over step and id only, so the window never decides what a tool is", () => {
    const plain = candidate("o/plain", []);
    const picks = tickedTools(view([plain]), defaultToolTicks(view([plain])));
    expect(picks).toEqual([{ step: "a", id: "o/plain" }]);
  });

  it("asks for an agreement only when a ticked tool has an unusual line", () => {
    const odd = candidate("o/odd", [line("x", "unusual", "why")]);
    const v = view([odd]);
    expect(unusualTicked(v, new Set())).toBe(false);
    expect(unusualTicked(v, new Set([toolKey({ step: "a", id: "o/odd" })]))).toBe(true);
  });

  it("says in words what each line is", () => {
    expect(setupWord(line("pip install x")).word).toMatch(/usual/i);
    expect(setupWord(line("x", "unusual", "it runs a script")).word).toContain("it runs a script");
    const never = setupWord(line("curl x", "refused", "curl is not allowed"));
    expect(never.word).toMatch(/not be run/i);
    expect(never.tone).toBe("bad");
  });
});

describe("the cards of a step's tools", () => {
  it("shows a tool that is not installed as something to add", () => {
    const flow = flowWith(["lead-finder"]);
    const [card] = programCards(agent(["lead-finder"]), flow.meta.requires.tools!, [state("lead-finder", false)]);
    expect(card).toMatchObject({ name: "lead-finder", installed: false, tone: "bad" });
    expect(card.word).toMatch(/not installed/i);
  });

  it("shows a missing value by its name", () => {
    const flow = flowWith(["lead-finder"]);
    const [card] = programCards(agent(["lead-finder"]), flow.meta.requires.tools!, [state("lead-finder", true, false)]);
    expect(card.missing).toEqual(["KEY"]);
    expect(card.word).toContain("KEY");
  });

  it("is ready when installed and every value is set", () => {
    const flow = flowWith(["lead-finder"]);
    const [card] = programCards(agent(["lead-finder"]), flow.meta.requires.tools!, [state("lead-finder", true, true)]);
    expect(card.tone).toBe("ok");
  });

  it("is not called bad before it has been looked at", () => {
    const flow = flowWith(["lead-finder"]);
    const [card] = programCards(agent(["lead-finder"]), flow.meta.requires.tools!, undefined);
    expect(card.tone).toBe("quiet");
  });

  it("has none for a step that names none, or a step that is not an agent", () => {
    const flow = flowWith([]);
    expect(programCards(agent([]), flow.meta.requires.tools!, [])).toEqual([]);
    expect(programCards({ id: "c", type: "checkpoint" }, flow.meta.requires.tools!, [])).toEqual([]);
  });
});

describe("a flow that was opened", () => {
  it("lists the tools that are not here yet", () => {
    const flow = flowWith(["lead-finder"]);
    expect(missingTools(flow, [state("lead-finder", false), state("other", true)])).toEqual(["lead-finder"]);
    expect(missingTools(flow, undefined)).toEqual([]);
  });
});

describe("adding a tool that came in a flow file", () => {
  it("refuses one with a line that is never run, and says which", () => {
    const setup = [line("pip install x"), line("curl http://x", "refused", "curl is not allowed")];
    expect(installBlock(setup)).toContain("curl http://x");
    expect(installBlock([line("pip install x")])).toBeNull();
  });

  it("asks for agreement only for an unusual line", () => {
    expect(needsAgreement([line("pip install x")])).toBe(false);
    expect(needsAgreement([line("x", "unusual", "why")])).toBe(true);
  });
});

describe("what stops a run", () => {
  it("names the step and the program that is not installed", () => {
    const flow = flowWith(["lead-finder"]);
    const lines = toolProblems(flow, [state("lead-finder", false)]);
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatch(/^Step 'a': /);
    expect(lines[0]).toContain("lead-finder");
  });

  it("names a value that was never given", () => {
    const flow = flowWith(["lead-finder"]);
    expect(toolProblems(flow, [state("lead-finder", true, false)])[0]).toContain("KEY");
    expect(toolProblems(flow, [state("lead-finder", true, true)])).toEqual([]);
  });

  it("says nothing before the programs have been looked at", () => {
    expect(toolProblems(flowWith(["lead-finder"]), undefined)).toEqual([]);
  });
});
