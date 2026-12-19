import { describe, expect, it } from "vitest";
import type { ChatItem } from "./chat";
import { boardCaptions, boardGraph, boardRun, boardSummary, missionNews, type MissionView } from "./mission";

const piece = (patch: Partial<MissionView["pieces"][number]>): MissionView["pieces"][number] => ({
  id: "a",
  title: "",
  after: [],
  state: "to_write",
  flow: null,
  job: null,
  doing: null,
  cost_usd: null,
  error: null,
  ...patch,
});

const view: MissionView = {
  name: "Tiny web OS",
  goal: "A small desktop",
  file: "C:/work/missions/tiny-web-os.md",
  budget_usd: 2,
  spent_usd: 0.25,
  pieces: [
    piece({ id: "design", title: "Design it", state: "done", flow: "designer", job: "r1", cost_usd: 0.25 }),
    piece({ id: "build", title: "Build it", after: ["design"], state: "running", flow: "builder", doing: "a: Writing" }),
    piece({ id: "shown", after: ["build"], state: "to_write" }),
  ],
};

describe("the board of a mission", () => {
  it("draws each piece as a call, with a line from what it needs", () => {
    const graph = boardGraph(view);

    expect(graph.nodes.map((node) => [node.id, node.type])).toEqual([
      ["design", "flow"],
      ["build", "flow"],
      ["shown", "flow"],
    ]);
    expect(graph.edges).toEqual(["design -> build", "build -> shown"]);
    expect(graph.nodes[0]).toMatchObject({ calls: "designer" });
  });

  it("shows which pieces are done, running or failed, and leaves the rest plain", () => {
    const run = boardRun(view);

    expect(run.nodes.design?.status).toBe("done");
    expect(run.nodes.build).toMatchObject({ status: "running", doing: "a: Writing" });
    expect(run.nodes.shown).toBeUndefined();

    const stopped = boardRun({
      ...view,
      pieces: [piece({ id: "x", state: "failed", error: "no" }), piece({ id: "y", state: "paused" })],
    });
    expect(stopped.nodes.x?.status).toBe("failed");
    expect(stopped.nodes.y).toMatchObject({ status: "running", doing: "Paused" });
  });

  it("says under each piece what it is, how it stands and what it cost", () => {
    expect(boardCaptions(view)).toEqual({
      design: "Design it · $0.25",
      build: "Build it",
      shown: "Planned",
    });
    const next = { ...view, pieces: [piece({ id: "w", state: "waiting" }), piece({ id: "r", state: "ready" })] };
    expect(boardCaptions(next)).toEqual({ w: "Waiting for others", r: "Ready to start" });
  });

  it("sums the mission up in a line", () => {
    expect(boardSummary(view)).toBe("1 of 3 pieces done · $0.25 of $2.00");
  });

  it("says what was taken from earlier work, and what that saved", () => {
    const reused = {
      ...view,
      saved_usd: 0.5,
      pieces: [piece({ id: "design", title: "Design it", state: "done", cost_usd: 0, reused: true })],
    };
    expect(boardCaptions(reused)).toEqual({ design: "Design it · Reused" });
    expect(boardSummary(reused)).toBe("1 of 1 pieces done · $0.25 of $2.00 · $0.50 saved");
  });
});

describe("news of a mission in the chat", () => {
  const job = { id: "r1", flow: "Build", source: null, state: "running", step: null, costUsd: 0, model: null, inputs: {}, result: null, error: null, started: 1 } as const;
  const items: ChatItem[] = [
    { type: "you", text: "Make it" },
    { type: "tool", id: "t1", name: "mcp__noon__set_piece", summary: "design", state: "running" },
    { type: "ask", id: "q1", tool: "mcp__noon__propose_mission", summary: "Tiny web OS", input: {}, risky: true, wants: [], answer: null },
    { type: "job", job: { ...job, inputs: {} } },
    { type: "claude", text: "Work" },
  ];
  const now = missionNews(items);
  const with_ = (at: number, item: ChatItem) => missionNews(items.map((old, i) => (i === at ? item : old)));

  it("is the same while only words are being written", () => {
    expect(with_(4, { type: "claude", text: "Working on it" })).toBe(now);
  });

  it("changes when a tool ends, a question is answered, or a flow gets on", () => {
    expect(with_(1, { ...(items[1] as Extract<ChatItem, { type: "tool" }>), state: "ok" })).not.toBe(now);
    expect(with_(2, { ...(items[2] as Extract<ChatItem, { type: "ask" }>), answer: "allowed" })).not.toBe(now);
    for (const patch of [{ state: "succeeded" }, { step: "a: Writing" }, { costUsd: 0.1 }] as const) {
      expect(with_(3, { type: "job", job: { ...job, inputs: {}, ...patch } })).not.toBe(now);
    }
  });

  it("is empty for an empty chat", () => {
    expect(missionNews([])).toBe("");
  });
});
