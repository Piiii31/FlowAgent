import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AgentNode, Flow } from "../flow/types";
import { NodeSettings } from "./NodeSettings";

const LABEL = "Let this step start this file&#x27;s flows";

function settings(node: AgentNode, keeps: boolean): string {
  const flow: Flow = {
    meta: { flowagent: 1, name: "t", description: "", requires: { skills: [], mcp: [] } },
    body: "",
    graph: { nodes: [node], edges: [] },
    flows: keeps ? { build: { nodes: [{ id: "a", type: "agent", prompt: "build" }] } } : undefined,
  };
  const none = () => {};
  return renderToStaticMarkup(
    <NodeSettings
      flow={flow}
      path={[]}
      node={node}
      skills={[]}
      folder=""
      onPatch={none}
      onAddConnector={none}
      onRename={none}
      onRemove={none}
      onEnter={none}
      onWeb={none}
    />,
  );
}

const step: AgentNode = { id: "m", type: "agent", prompt: "go" };

describe("a step's settings", () => {
  it("offers to let it start flows only when the file keeps some", () => {
    expect(settings(step, true)).toContain(LABEL);
    expect(settings(step, false)).not.toContain(LABEL);
  });

  it("still shows it on a step that already does, so it can be turned off", () => {
    expect(settings({ ...step, manage: true }, false)).toContain(LABEL);
  });
});

describe("a step that is checked", () => {
  it("shows what must be so and what is done when it fails", () => {
    const html = settings({ ...step, check: "npm test passes", on_fail: { retry: 2, flow: "build" } }, true);
    for (const words of [
      "Check when done",
      "npm test passes",
      "Try again, times",
      "Then on another model",
      "Then run a flow of this file",
    ]) {
      expect(html).toContain(words);
    }
  });

  it("offers no flow to fall back on when the file keeps none", () => {
    expect(settings(step, false)).toContain("Check when done");
    expect(settings(step, false)).not.toContain("Then run a flow of this file");
  });

  it("has none of it on a step that only plans", () => {
    expect(settings({ ...step, mode: "plan" }, true)).not.toContain("Check when done");
  });
});
