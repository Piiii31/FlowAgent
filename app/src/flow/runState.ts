// What a running flow has told us so far.

export type RunStatus = "running" | "succeeded" | "failed" | "cancelled";
export type NodeStatus = "running" | "done" | "failed" | "skipped" | "stopped";

/** A helper a step started, with a part of its task. */
export interface Helper {
  id: string;
  name: string;
  task: string;
  /** What it is doing now. */
  doing: string;
  /** `null` while it works, and for good if the run was stopped first. */
  ok: boolean | null;
  answer: string;
}

export interface NodeRun {
  status: NodeStatus;
  /** What is being written now. */
  text: string;
  output?: string;
  error?: string;
  progress?: string;
  /** What it was asked, with the answers it was handed filled in. */
  given?: string;
  /** Its result comes from an earlier run; it did not run this time. */
  kept?: boolean;
  /** "Reading report.docx", while it does that. */
  doing?: string;
  warnings: string[];
  cost: number;
  tokensIn: number;
  tokensOut: number;
  /** More than one when the node sits in a loop. */
  runs: number;
  helpers: Helper[];
}

export interface Waiting {
  node: string;
  message: string;
  input: string;
  /** `input` is Claude's plan for the step. */
  plan: boolean;
}

/** One thing that happened, for the Logs list. */
export interface LogLine {
  /** Milliseconds since 1970. */
  at: number;
  kind: "started" | "progress" | "warning" | "done" | "skipped" | "failed" | "waiting";
  /** The step it is about; the lines about the whole run have none. */
  node?: string;
  text: string;
}

export interface RunState {
  id: string | null;
  status: RunStatus;
  nodes: Record<string, NodeRun>;
  cost: number;
  checkpoints: Waiting[];
  error?: string;
  log: LogLine[];
}

interface Finished {
  node: string;
  output: string;
  cost_usd: number;
  input_tokens: number;
  output_tokens: number;
}

type HelperNews =
  | { state: "started"; name: string; task: string }
  | { state: "doing"; doing: string }
  | { state: "ended"; ok: boolean; answer: string };

interface HelperEvent {
  node: string;
  id: string;
  news: HelperNews;
}

export type RunEvent =
  | { kind: "started" | "skipped" | "kept"; data: string }
  | { kind: "text"; data: { node: string; delta: string } }
  | { kind: "progress" | "warning"; data: { node: string; message: string } }
  | { kind: "doing"; data: { node: string; doing: string } }
  | { kind: "given"; data: { node: string; text: string } }
  | { kind: "failed"; data: { node: string; error: string } }
  | { kind: "finished"; data: Finished }
  | { kind: "helper"; data: HelperEvent };

export type Update =
  | { type: "event"; run: string; event: RunEvent }
  | ({ type: "checkpoint"; run: string } & Waiting)
  | {
      type: "done";
      run: string;
      status: RunStatus;
      cost_usd: number | null;
      error: string | null;
    };

export function started(): RunState {
  return { id: null, status: "running", nodes: {}, cost: 0, checkpoints: [], log: [] };
}

const blank: NodeRun = {
  status: "running",
  text: "",
  warnings: [],
  cost: 0,
  tokensIn: 0,
  tokensOut: 0,
  runs: 0,
  helpers: [],
};

function change(state: RunState, id: string, edit: (node: NodeRun) => Partial<NodeRun>): RunState {
  const node = state.nodes[id] ?? blank;
  return { ...state, nodes: { ...state.nodes, [id]: { ...node, ...edit(node) } } };
}

export function answered(state: RunState, node: string): RunState {
  return { ...state, checkpoints: state.checkpoints.filter((c) => c.node !== node) };
}

function helped(helpers: Helper[], { id, news }: HelperEvent): Helper[] {
  if (news.state === "started") {
    const { name, task } = news;
    return [...helpers, { id, name, task, doing: "", ok: null, answer: "" }];
  }
  return helpers.map((helper) => {
    if (helper.id !== id) return helper;
    if (news.state === "doing") return { ...helper, doing: news.doing };
    // The end is told twice; the second time with the whole answer.
    return { ...helper, doing: "", ok: news.ok, answer: news.answer || helper.answer };
  });
}

function applyEvent(state: RunState, event: RunEvent): RunState {
  switch (event.kind) {
    case "started":
      return change(state, event.data, (n) => ({
        status: "running",
        text: "",
        error: undefined,
        doing: undefined,
        given: undefined,
        kept: undefined,
        runs: n.runs + 1,
      }));
    case "kept":
      return change(state, event.data, () => ({ kept: true }));
    case "skipped":
      return change(state, event.data, () => ({ status: "skipped" }));
    case "text":
      return change(state, event.data.node, (n) => ({ text: n.text + event.data.delta, doing: undefined }));
    case "doing":
      return change(state, event.data.node, () => ({ doing: event.data.doing }));
    case "given":
      return change(state, event.data.node, (n) => ({ given: n.given ?? event.data.text }));
    case "progress":
      return change(state, event.data.node, () => ({
        status: "running",
        progress: event.data.message,
      }));
    case "warning":
      return change(state, event.data.node, (n) => ({
        warnings: [...n.warnings, event.data.message],
      }));
    case "failed":
      return change(answered(state, event.data.node), event.data.node, () => ({
        status: "failed",
        error: event.data.error,
        doing: undefined,
      }));
    case "finished": {
      const done = event.data;
      const next = change(answered(state, done.node), done.node, (n) => ({
        status: "done",
        doing: undefined,
        text: done.output,
        output: done.output,
        cost: n.cost + done.cost_usd,
        tokensIn: n.tokensIn + done.input_tokens,
        tokensOut: n.tokensOut + done.output_tokens,
        // A loop node never says it started.
        runs: Math.max(n.runs, 1),
      }));
      return { ...next, cost: next.cost + done.cost_usd };
    }
    case "helper":
      return change(state, event.data.node, (n) => ({ helpers: helped(n.helpers, event.data) }));
  }
}

/** What an event adds to the log, if anything: written text is not a line. */
function lineFor(state: RunState, event: RunEvent): Omit<LogLine, "at"> | null {
  switch (event.kind) {
    case "started": {
      const again = (state.nodes[event.data]?.runs ?? 0) > 0 ? " again" : "";
      return { kind: "started", node: event.data, text: `${event.data} started${again}` };
    }
    case "skipped":
      return { kind: "skipped", node: event.data, text: `${event.data} was skipped` };
    case "progress":
    case "warning": {
      const { node, message } = event.data;
      return { kind: event.kind, node, text: `${node}: ${message}` };
    }
    case "failed":
      return { kind: "failed", node: event.data.node, text: `${event.data.node} failed` };
    case "kept":
      return { kind: "done", node: event.data, text: `${event.data} kept from the last run` };
    case "finished":
      // A kept step has had its line.
      if (state.nodes[event.data.node]?.kept) return null;
      return { kind: "done", node: event.data.node, text: `${event.data.node} finished` };
    case "text":
    case "doing":
    case "given":
      return null;
    case "helper": {
      const { node, id, news } = event.data;
      const known = state.nodes[node]?.helpers.find((helper) => helper.id === id);
      const about = (name: string, what: string) => ({
        kind: "progress" as const,
        node,
        text: `${node}: helper ${name} ${what}`,
      });
      if (news.state === "started") return about(news.name, "started");
      // Only the first news of an end is a line.
      if (news.state !== "ended" || !known || known.ok !== null) return null;
      return about(known.name, news.ok ? "finished" : "failed");
    }
  }
}

/** A question comes straight to the window, while the events that led up to it
 *  queue behind. Whatever lands this soon after it happened before it. */
const OVERTAKEN_MS = 50;

function logged(state: RunState, line: Omit<LogLine, "at"> | null, at: number): LogLine[] {
  const last = state.log.at(-1);
  // A step says where it is more often than that changes.
  if (!line || (line.kind === "progress" && last?.text === line.text)) return state.log;
  const next = { at, ...line };
  let before = state.log.length;
  while (
    next.kind !== "waiting" &&
    state.log[before - 1]?.kind === "waiting" &&
    at - state.log[before - 1].at < OVERTAKEN_MS
  )
    before--;
  return [...state.log.slice(0, before), next, ...state.log.slice(before)];
}

const ENDED: Record<RunStatus, Pick<LogLine, "kind" | "text">> = {
  running: { kind: "progress", text: "The run goes on" },
  succeeded: { kind: "done", text: "The run finished" },
  failed: { kind: "failed", text: "The run failed" },
  cancelled: { kind: "skipped", text: "The run was stopped" },
};

export function apply(state: RunState, update: Update, at = Date.now()): RunState {
  // The first update can arrive before we are told the run's id.
  if (state.id !== null && update.run !== state.id) return state;
  const mine = { ...state, id: update.run };
  switch (update.type) {
    case "event":
      return {
        ...applyEvent(mine, update.event),
        log: logged(mine, lineFor(mine, update.event), at),
      };
    case "checkpoint": {
      const { node, message, input, plan } = update;
      const line = { kind: "waiting" as const, node, text: `${node} is waiting for you` };
      return {
        ...mine,
        checkpoints: [...mine.checkpoints, { node, message, input, plan }],
        log: logged(mine, line, at),
      };
    }
    case "done": {
      const nodes = Object.fromEntries(
        Object.entries(mine.nodes).map(([id, node]) => [
          id,
          node.status === "running" ? { ...node, status: "stopped" as const } : node,
        ]),
      );
      return {
        ...mine,
        nodes,
        status: update.status,
        cost: update.cost_usd ?? mine.cost,
        error: update.error ?? undefined,
        checkpoints: [],
        // The end of a run is not overtaken by anything.
        log: [...mine.log, { at, ...ENDED[update.status] }],
      };
    }
  }
}
