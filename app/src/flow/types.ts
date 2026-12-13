// The shape of a flow as Rust sends and receives it. Rust is the only judge of
// whether one is valid, so nothing here checks more than the screens need.

export type InputKind = "text" | "url" | "path";

export interface InputSpec {
  type: InputKind;
  label?: string;
  required: boolean;
  default?: string;
}

export interface SkillRef {
  repo: string;
  path: string;
  ref: string;
}

export interface McpServer {
  name: string;
  config: unknown;
}

export interface Meta {
  flowagent: number;
  name: string;
  description: string;
  inputs?: Record<string, InputSpec>;
  requires: { skills: SkillRef[]; mcp: McpServer[] };
  permissions?: string[];
  budget_usd?: number;
}

export interface Graph {
  nodes: FlowNode[];
  /** `from -> to` */
  edges: string[];
}

export interface Flow {
  meta: Meta;
  body: string;
  graph: Graph;
}

/** `safe` is left out of the file. */
export type StepMode = "safe" | "plan" | "auto";

export interface AgentNode {
  id: string;
  type: "agent";
  prompt: string;
  model?: string;
  effort?: string;
  mode?: StepMode;
  browser?: boolean;
  /** It may start helper agents of its own. */
  helpers?: boolean;
  skills?: string[];
  mcp?: string[];
  /** The apps in `mcp` whose data this step may change. */
  may_change?: string[];
  budget_usd?: number;
}

export interface SplitNode {
  id: string;
  type: "split";
  mode: "same" | "divide";
  prompt?: string;
  model?: string;
  effort?: string;
}

export interface Participant {
  model?: string;
  effort?: string;
  skills?: string[];
  mcp?: string[];
  role?: string;
}

export interface DebateNode {
  id: string;
  type: "debate";
  participants: Participant[];
  max_rounds: number;
  stop: "agreement" | "rounds";
  prompt?: string;
  judge_model?: string;
}

export interface MergeNode {
  id: string;
  type: "merge";
  strategy: "combine" | "pick_best" | "vote";
  prompt?: string;
  model?: string;
  effort?: string;
}

export interface LoopNode {
  id: string;
  type: "loop";
  body: Graph;
  max_iterations: number;
  until: string;
  judge_model?: string;
}

/** A whole flow as one step: its steps live inside it and run once. */
export interface FlowStepNode {
  id: string;
  type: "flow";
  description?: string;
  body: Graph;
}

export interface CheckpointNode {
  id: string;
  type: "checkpoint";
  message?: string;
}

export type FlowNode =
  | FlowStepNode
  | AgentNode
  | SplitNode
  | DebateNode
  | MergeNode
  | LoopNode
  | CheckpointNode;

export type NodeType = FlowNode["type"];
