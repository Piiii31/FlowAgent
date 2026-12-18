// What an imported flow still needs: a connector for each service its steps used in n8n. The
// need is kept by the window for as long as the flow is open; the flow file itself has no place
// for it, and a connector is only added once the person has seen its settings.

import { withConnector } from "./connectorStatus";
import { addConnector } from "./connectors";
import { allNodes, pathTo, updateNode } from "./graph";
import type { N8nNeed } from "./n8n";
import type { Flow, FlowNode } from "./types";

/** The connector the person chose, added to the flow and given to each step that needs it. */
export function meetNeed(flow: Flow, need: N8nNeed, name: string, config: unknown): Flow {
  const added = addConnector(flow, name, config);
  let next = added.flow;
  for (const id of need.steps) {
    const path = pathTo(next, id);
    const node = allNodes(next.graph).find((one) => one.id === id);
    if (path && node) next = updateNode(next, path, id, withConnector(node, added.name, true));
  }
  return next;
}

const names = (node: FlowNode): string[] =>
  node.type === "agent" ? (node.mcp ?? []) : node.type === "debate" ? node.participants.flatMap((one) => one.mcp ?? []) : [];

/** The needs that steps still have no connector for. A connector whose name holds the
 *  service's search words counts, so one the person added by hand is not asked for again. */
export function needsLeft(needs: N8nNeed[], flow: Flow): N8nNeed[] {
  const nodes = allNodes(flow.graph);
  return needs.filter((need) => {
    const word = need.search.replace(/[^a-z0-9]/gi, "").toLowerCase();
    const steps = need.steps.map((id) => nodes.find((node) => node.id === id));
    if (steps.some((step) => !step)) return true;
    return steps.some((step) => !names(step!).some((name) => name.replace(/[^a-z0-9]/gi, "").toLowerCase().includes(word)));
  });
}
