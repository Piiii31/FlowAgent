// Calling a flow that was saved on its own: a step that is given what it asks for, and hands
// back what the flow made. Noon fills the step's body with a copy of that flow.

import { idFrom } from "./combine";
import { allIds, freeId, graphAt, withGraph, type Path } from "./graph";
import type { Flow, FlowNode } from "./types";
import { wire } from "./wire";

/** One input a called flow asks for, and what to give it to start with. */
export interface Ask {
  name: string;
  label: string;
  /** The person must say what to give it: nothing fills it in. */
  required: boolean;
  /** What it is given until they say otherwise. */
  start: string;
  hint: string;
}

const KINDS: Record<string, string> = {
  url: "a web address",
  path: "a file or folder",
  file: "a file",
  image: "a picture",
  pdf: "a PDF",
  folder: "a folder",
};

/** What a called flow asks for. The first one starts as what the step before made, so that the
 *  result of one flow is the input of the next. */
export function asks(called: Flow, after: string | null): Ask[] {
  return Object.entries(called.meta.inputs ?? {}).map(([name, spec], at) => ({
    name,
    label: spec.label?.trim() || name,
    required: spec.required === true && spec.default === undefined,
    start: at === 0 && after ? `{{${after}.output}}` : "",
    hint: KINDS[spec.type] ?? "some words",
  }));
}

/** What the answers say, without the inputs left empty. A flow fills in the ones it has a
 *  default for. */
export function given(answers: Record<string, string>): Record<string, string> {
  return Object.fromEntries(Object.entries(answers).filter(([, text]) => text.trim() !== ""));
}

/** The inputs still to be answered before the call can be added. */
export function missing(list: Ask[], answers: Record<string, string>): string[] {
  return list.filter((ask) => ask.required && !(answers[ask.name] ?? "").trim()).map((ask) => ask.label);
}

/** A call of the saved flow named `name`, in the graph at `path`, fed by `after` when that is a
 *  step there. Its body is empty: Noon copies the flow in (`flowExpand`) before it is used. */
export function callStep(
  into: Flow,
  name: string,
  inputs: Record<string, string>,
  path: Path = [],
  after: string | null = null,
): { flow: Flow; id: string } {
  const id = freeId(new Set([...allIds(into.graph), "inputs"]), idFrom(name));
  const card: FlowNode = { id, type: "flow", calls: name, with: inputs, body: { nodes: [], edges: [] } };
  const flow = withGraph(into, path, (graph) => ({ ...graph, nodes: [...graph.nodes, card] }));
  const fed = graphAt(into, path).nodes.some((node) => node.id === after);
  return { flow: fed ? wire(flow, path, after!, id) : flow, id };
}
