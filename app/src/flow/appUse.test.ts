import { describe, expect, it } from "vitest";
import { agreed, appOf, changeAllowed, toAllow, type FlowApp } from "./appUse";
import { connectorProblems, fromReport, withConnector } from "./connectorStatus";
import { dropMcpServer } from "./graph";
import type { AgentNode, Flow } from "./types";

const crm = (patch: Partial<FlowApp> = {}): FlowApp => ({
  connector: "crm",
  app: "crm",
  name: "Customers",
  hasData: true,
  steps: ["look"],
  changing: [],
  allowed: false,
  reaches: [],
  ...patch,
});

describe("appOf", () => {
  it("knows a connector that stands for one of your apps", () => {
    expect(appOf({ app: "crm" })).toBe("crm");
    expect(appOf({ app: "crm", command: "x" })).toBeNull();
    expect(appOf({ command: "x" })).toBeNull();
    expect(appOf({ app: 1 })).toBeNull();
    expect(appOf(null)).toBeNull();
  });
});

describe("toAllow", () => {
  it("asks about an app this flow has no yes for", () => {
    expect(toAllow([crm()], {})).toEqual({ quiet: [], ask: [crm()] });
  });

  it("has nothing to ask when the flow is allowed as it reads", () => {
    expect(toAllow([crm({ allowed: true })], {})).toEqual({ quiet: [], ask: [] });
  });

  it("does not ask again for a small edit after a yes", () => {
    const yes = agreed({}, [crm({ changing: ["look"], reaches: ["the web"] })]);

    expect(toAllow([crm({ changing: ["look"] })], yes)).toEqual({ quiet: ["crm"], ask: [] });
  });

  it("asks again when a step may newly change data, or the flow reaches further", () => {
    const yes = agreed({}, [crm()]);
    const writes = crm({ changing: ["look"] });
    const loud = crm({ reaches: ["the web"] });

    expect(toAllow([writes], yes).ask).toEqual([writes]);
    expect(toAllow([loud], yes).ask).toEqual([loud]);
  });

  it("leaves what cannot run to the run, which says why", () => {
    const gone = crm({ name: null, hasData: false });
    const empty = crm({ hasData: false });

    expect(toAllow([gone, empty], {})).toEqual({ quiet: [], ask: [] });
  });

  it("takes a step you switch on yourself as your yes for that step", () => {
    const yes = changeAllowed(agreed({}, [crm()]), "crm", "look");

    expect(toAllow([crm({ changing: ["look"] })], yes).quiet).toEqual(["crm"]);
    // It says nothing about an app you have not agreed to yet.
    expect(changeAllowed({}, "crm", "look")).toEqual({});
  });
});

const flow: Flow = {
  meta: {
    flowagent: 1,
    name: "F",
    description: "",
    requires: { skills: [], mcp: [{ name: "crm", config: { app: "crm" } }] },
  },
  body: "",
  graph: {
    nodes: [{ id: "a", type: "agent", prompt: "p", mcp: ["crm"], may_change: ["crm"] }],
    edges: [],
  },
};

describe("taking an app away", () => {
  it("also takes away that the step may change it", () => {
    const step = flow.graph.nodes[0]!;

    expect(withConnector(step, "crm", false)).toEqual({ mcp: [], may_change: undefined });
    expect(withConnector(step, "other", true)).toEqual({
      mcp: ["crm", "other"],
      may_change: ["crm"],
    });
    const left = dropMcpServer(flow, "crm").graph.nodes[0] as AgentNode;
    expect(left.may_change).toBeUndefined();
    expect(left.mcp).toBeUndefined();
  });
});

describe("an app that is not here", () => {
  it("stops the run and says which step", () => {
    const state = fromReport({ status: "missing-app", missing: [] });

    expect(state.status).toBe("missing-app");
    expect(connectorProblems(flow, { crm: state }).blocking).toEqual([
      "Step 'a': crm is an app that is not on this computer, or has no data yet.",
    ]);
  });
});
