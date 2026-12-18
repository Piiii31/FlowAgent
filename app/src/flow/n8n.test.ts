import { describe, expect, it } from "vitest";
import { emptyFlow } from "./graph";
import { jobDescription, jobFor, mixFlows, servicesOf, stepCount, type N8nImported } from "./n8n";
import type { AgentNode, Flow } from "./types";

const agent = (id: string, prompt = ""): AgentNode => ({ id, type: "agent", prompt });

function imported(
  name: string,
  ids: string[],
  extra: Partial<N8nImported> = {},
  edges: string[] = [],
): N8nImported {
  const empty = emptyFlow();
  const flow: Flow = {
    ...empty,
    meta: { ...empty.meta, name, description: `Imported from the n8n workflow "${name}".` },
    body: `# ${name}\n\nImported from an n8n workflow.`,
    graph: { nodes: ids.map((id) => agent(id)), edges },
  };
  return {
    flow,
    report: { carried: [], rewritten: [], leftOut: [], notes: [], schedule: null, keysRemoved: 0, nodes: ids.length },
    needs: [],
    digest: "",
    ...extra,
  };
}

describe("putting n8n workflows into one flow without Claude", () => {
  it("keeps every step and line of every workflow, side by side", () => {
    const a = imported("Daily report", ["read", "send"], {}, ["read -> send"]);
    const b = imported("Triage", ["classify", "reply"], {}, ["classify -> reply"]);
    const mixed = mixFlows([a, b]);
    expect(mixed.graph.nodes.map((n) => n.id)).toEqual(["read", "send", "classify", "reply"]);
    expect(mixed.graph.edges).toEqual(["read -> send", "classify -> reply"]);
  });

  it("renames a step whose name is taken, so nothing is lost", () => {
    const mixed = mixFlows([imported("A", ["read"]), imported("B", ["read"]), imported("C", ["read"])]);
    const ids = mixed.graph.nodes.map((n) => n.id);
    expect(new Set(ids).size).toBe(3);
    expect(ids[0]).toBe("read");
  });

  it("names the mix after what went into it, and keeps each body", () => {
    const mixed = mixFlows([imported("Daily report", ["a"]), imported("Triage", ["b"])]);
    expect(mixed.meta.name).toBe("Daily report and Triage");
    expect(mixed.meta.description).toContain("Daily report");
    expect(mixed.meta.description).toContain("Triage");
    expect(mixed.body).toContain("# Daily report");
    expect(mixed.body).toContain("# Triage");
  });

  it("names a long list by its first two and a count", () => {
    const list = ["One", "Two", "Three", "Four"].map((n) => imported(n, [n.toLowerCase()]));
    expect(mixFlows(list).meta.name).toBe("One, Two and 2 more");
  });

  it("gives one workflow back unchanged", () => {
    const a = imported("Only", ["a"]);
    expect(mixFlows([a])).toEqual(a.flow);
  });

  it("will not mix nothing", () => {
    expect(() => mixFlows([])).toThrow();
  });
});

describe("what the workflows need", () => {
  it("lists each service once, in the order first met", () => {
    const need = (service: string) => ({ service, search: service.toLowerCase(), steps: ["x"] });
    const list = [
      imported("A", ["a"], { needs: [need("Gmail"), need("Slack")] }),
      imported("B", ["b"], { needs: [need("slack"), need("Notion")] }),
    ];
    expect(servicesOf(list)).toEqual(["Gmail", "Slack", "Notion"]);
  });

  it("counts steps inside loops too", () => {
    const inner = imported("L", ["a"]);
    inner.flow.graph.nodes.push({
      id: "loop",
      type: "loop",
      max_iterations: 3,
      until: "done",
      body: { nodes: [agent("x"), agent("y")], edges: [] },
    });
    expect(stepCount(inner.flow)).toBe(4);
  });
});

describe("asking Claude to mix or improve", () => {
  it("is a mix for two or more workflows and an upgrade for one", () => {
    expect(jobFor([imported("A", ["a"]), imported("B", ["b"])], "").goal).toBe("mix");
    expect(jobFor([imported("A", ["a"])], "").goal).toBe("upgrade");
  });

  it("sends the drafts and what each did, and nothing else of the report", () => {
    const a = imported("A", ["a"], { digest: "It read a sheet." });
    a.report.keysRemoved = 2;
    const job = jobFor([a], "  keep it short  ");
    expect(job.drafts).toEqual([{ flow: a.flow, digest: "It read a sheet." }]);
    expect(Object.keys(job.drafts[0]).sort()).toEqual(["digest", "flow"]);
    expect(job.wish).toBe("keep it short");
  });

  it("keeps the plain draft to fall back on", () => {
    const list = [imported("A", ["a"]), imported("B", ["b"])];
    expect(jobFor(list, "").draft).toEqual(mixFlows(list));
  });

  it("says in a line what is being done", () => {
    expect(jobDescription(jobFor([imported("A", ["a"]), imported("B", ["b"])], ""))).toBe(
      "Mix the n8n workflows A and B into one flow.",
    );
    expect(jobDescription(jobFor([imported("A", ["a"])], ""))).toBe("Improve the n8n workflow A.");
  });
});

