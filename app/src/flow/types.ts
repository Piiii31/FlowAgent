// The shape of a flow as Rust sends and receives it. Rust is the only judge of
// whether one is valid, so nothing here checks more than the screens need.

export type InputKind = "text" | "url" | "path" | "file" | "image" | "pdf" | "folder";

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

/** A public program from GitHub, pinned to one commit. */
export interface ToolRef {
  name: string;
  repo: string;
  /** The whole commit, never a branch name. */
  ref: string;
  about?: string;
  /** Lines run once, one program each, to set it up. */
  setup?: string[];
  /** The line that starts it, from its own folder. */
  run: string;
  /** Names of the variables it reads, such as a key. */
  env?: string[];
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
  requires: { skills: SkillRef[]; mcp: McpServer[]; tools?: ToolRef[] };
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
  /** Programs from GitHub the flow carries, by name. */
  tools?: string[];
  budget_usd?: number;
  /** The most turns Claude may take. */
  max_turns?: number;
  /** How long the step may run, in minutes. */
  timeout_minutes?: number;
  /** The most tool calls the step may make. */
  max_tool_calls?: number;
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
