import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { emptyFlow } from "../flow/graph";
import type { N8nImported } from "../flow/n8n";
import { N8nDialog } from "./N8nDialog";

function workflow(name: string, over: Partial<N8nImported["report"]> = {}, needs: string[] = []): N8nImported {
  const empty = emptyFlow();
  return {
    flow: {
      ...empty,
      meta: { ...empty.meta, name },
      graph: { nodes: [{ id: "a", type: "agent", prompt: "x" }, { id: "b", type: "agent", prompt: "y" }], edges: ["a -> b"] },
    },
    report: {
      carried: [{ node: "Read leads", note: "Became the step read_leads." }],
      rewritten: [{ node: "Code", note: "The code is not run. A step says what it does." }],
      leftOut: [{ node: "Sticky Note", note: "A note for people, not a step." }],
      notes: ["A link from Check back to Read was cut."],
      schedule: null,
      keysRemoved: 0,
      nodes: 3,
      ...over,
    },
    needs: needs.map((service) => ({ service, search: service.toLowerCase(), steps: ["a"] })),
    digest: "",
  };
}

const shown = (workflows: N8nImported[], problems: string[] = []) =>
  renderToStaticMarkup(
    <N8nDialog
      workflows={workflows}
      problems={problems}
      source="2 files"
      onCancel={() => {}}
      onOpen={() => {}}
      onClaude={() => {}}
    />,
  );

describe("reading n8n workflows", () => {
  test("says each workflow's name, its size and what became of its nodes", () => {
    const html = shown([workflow("Daily report")]);
    expect(html).toContain("Daily report");
    expect(html).toContain("3 nodes became 2 steps");
    expect(html).toContain("1 carried over");
    expect(html).toContain("1 said in words");
    expect(html).toContain("1 left out");
  });

  test("lists the three groups with a reason for every node", () => {
    const html = shown([workflow("Daily report")]);
    expect(html).toContain("Became the step read_leads.");
    expect(html).toContain("The code is not run. A step says what it does.");
    expect(html).toContain("A note for people, not a step.");
    expect(html).toContain("A link from Check back to Read was cut.");
  });

  test("names the services the steps need", () => {
    expect(shown([workflow("A", {}, ["Gmail", "Slack"])])).toContain("Needs Gmail, Slack");
  });

  test("says that n8n started it by itself, and that Noon does not", () => {
    const html = shown([workflow("A", { schedule: "every day at 9:00" })]);
    expect(html).toContain("every day at 9:00");
    expect(html).toMatch(/does not start flows by itself/i);
  });

  test("says how many keys were left out, and not to share the original", () => {
    const html = shown([workflow("A", { keysRemoved: 3 })]);
    expect(html).toContain("3 keys");
    expect(html).toMatch(/do not share the original/i);
  });

  test("offers each workflow on its own, and all of them in one flow when there are two or more", () => {
    expect(shown([workflow("A")])).not.toContain("in one flow");
    const html = shown([workflow("A"), workflow("B")]);
    expect(html).toContain("Put all 2 in one flow");
    expect((html.match(/Open this one/g) ?? []).length).toBe(2);
  });

  test("names the files that could not be read", () => {
    expect(shown([workflow("A")], ["broken.json: This is not an n8n workflow: no nodes."])).toContain("broken.json");
  });

  test("shows names from a file as plain text", () => {
    const html = shown([workflow("<img src=x onerror=alert(1)>")]);
    expect(html).not.toContain("<img src=x");
    expect(html).toContain("&lt;img src=x");
  });
});

describe("asking the AI for more", () => {
  test("offers a mix for two or more workflows", () => {
    const html = shown([workflow("A"), workflow("B")]);
    expect(html).toContain("Mix with AI");
    expect(html).not.toContain("Upgrade with AI");
  });

  test("offers an upgrade for one", () => {
    const html = shown([workflow("A")]);
    expect(html).toContain("Upgrade with AI");
    expect(html).not.toContain("Mix with AI");
  });

  test("says what the AI does, that nothing is added before the plan is read, and that it costs", () => {
    const html = shown([workflow("A")]);
    expect(html).toMatch(/skills/i);
    expect(html).toMatch(/programs from GitHub/i);
    expect(html).toMatch(/before anything is installed or run/i);
    expect(html).toMatch(/the model you choose next/i);
    expect(html).toMatch(/what that model costs/i);
    expect(html).not.toMatch(/your Claude plan/i);
  });

  test("lets the person say what they want, without having to", () => {
    const html = shown([workflow("A")]);
    expect(html).toContain('aria-label="What should the result do better? (optional)"');
  });
});

