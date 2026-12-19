// A mission approved in the chat, as the board beside it draws it.

import type { ChatItem } from "./chat";
import { money } from "./form";
import { started, type NodeRun, type RunState } from "./runState";
import type { Graph, Note, Zone } from "./types";

export type PieceState = "to_write" | "waiting" | "ready" | "running" | "paused" | "done" | "failed";

export interface PieceView {
  id: string;
  title: string;
  after: string[];
  state: PieceState;
  /** The worker or saved flow it calls, once written. */
  flow: string | null;
  job: string | null;
  /** What it is doing now. */
  doing: string | null;
  cost_usd: number | null;
  error: string | null;
  /** Its result was taken from an earlier mission, so it was not run. */
  reused?: boolean;
}

export interface MissionView {
  name: string;
  goal: string;
  file: string;
  budget_usd: number;
  spent_usd: number;
  /** What results taken from earlier missions spared. */
  saved_usd?: number;
  pieces: PieceView[];
  notes?: Note[];
  zones?: Zone[];
}

/** Each piece as a step that calls its flow, with a line from each piece it needs. */
export function boardGraph(mission: MissionView): Graph {
  return {
    nodes: mission.pieces.map((piece) => ({
      id: piece.id,
      type: "flow",
      description: piece.title,
      calls: piece.flow ?? undefined,
      body: { nodes: [], edges: [] },
    })),
    edges: mission.pieces.flatMap((piece) => piece.after.map((before) => `${before} -> ${piece.id}`)),
  };
}

const BLANK: NodeRun = {
  status: "running",
  text: "",
  warnings: [],
  cost: 0,
  tokensIn: 0,
  tokensOut: 0,
  runs: 1,
  helpers: [],
};

/** How each piece that has been started stands, as the canvas shows a run. */
export function boardRun(mission: MissionView): RunState {
  const nodes: Record<string, NodeRun> = {};
  for (const piece of mission.pieces) {
    const cost = piece.cost_usd ?? 0;
    if (piece.state === "done" || piece.state === "failed") {
      nodes[piece.id] = { ...BLANK, status: piece.state, cost, error: piece.error ?? undefined };
    } else if (piece.state === "running" || piece.state === "paused") {
      const doing = piece.state === "paused" ? "Paused" : (piece.doing ?? undefined);
      nodes[piece.id] = { ...BLANK, cost, doing };
    }
  }
  return { ...started(), nodes, cost: mission.spent_usd };
}

/** Words for what the card's mark does not say. */
const STANDING: Partial<Record<PieceState, string>> = {
  to_write: "Planned",
  waiting: "Waiting for others",
  ready: "Ready to start",
};

/** The line under each piece: what it is, how it stands and what it cost. */
export function boardCaptions(mission: MissionView): Record<string, string> {
  return Object.fromEntries(
    mission.pieces.map((piece) => [
      piece.id,
      [piece.title, STANDING[piece.state], piece.reused ? "Reused" : piece.cost_usd ? money(piece.cost_usd) : ""]
        .filter(Boolean)
        .join(" · "),
    ]),
  );
}

export function boardSummary(mission: MissionView): string {
  const done = mission.pieces.filter((piece) => piece.state === "done").length;
  const saved = mission.saved_usd ? ` · ${money(mission.saved_usd)} saved` : "";
  return `${done} of ${mission.pieces.length} pieces done · ${money(mission.spent_usd)} of ${money(mission.budget_usd)}${saved}`;
}

/** What in the chat can have changed the mission: the flows it started, how its tools went and
 *  what was answered. The board is asked for again when this changes, not at every word. */
export function missionNews(items: ChatItem[]): string {
  return items
    .map((item) => {
      if (item.type === "job") return `${item.job.id} ${item.job.state} ${item.job.step ?? ""} ${item.job.costUsd}`;
      if (item.type === "tool") return `${item.id} ${item.state}`;
      if (item.type === "ask") return `${item.id} ${item.answer ?? "open"}`;
      return "";
    })
    .filter(Boolean)
    .join("\n");
}
