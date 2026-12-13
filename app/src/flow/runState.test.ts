import { describe, expect, it } from "vitest";
import { answered, apply, started, type Update } from "./runState";

const event = (kind: string, data: unknown, run = "r1") =>
  ({ type: "event", run, event: { kind, data } }) as Update;

const finished = (node: string, output: string, cost = 0.5) =>
  event("finished", { node, output, cost_usd: cost, input_tokens: 10, output_tokens: 2 });

function play(...updates: Update[]) {
  return updates.reduce(apply, started());
}

describe("following a run", () => {
  it("collects what each node writes and costs", () => {
    const state = play(
      event("started", "a"),
      event("text", { node: "a", delta: "he" }),
      event("text", { node: "a", delta: "llo" }),
      finished("a", "hello"),
    );
    expect(state.id).toBe("r1");
    expect(state.nodes.a).toMatchObject({
      status: "done",
      text: "hello",
      output: "hello",
      cost: 0.5,
      runs: 1,
    });
    expect(state.cost).toBe(0.5);
  });

  it("starts a node's text again on its next round, and adds the cost", () => {
    const state = play(
      event("started", "a"),
      event("text", { node: "a", delta: "one" }),
      finished("a", "one"),
      event("progress", { node: "loop", message: "round 2 of 3" }),
      event("started", "a"),
      event("text", { node: "a", delta: "two" }),
      finished("a", "two"),
    );
    expect(state.nodes.a).toMatchObject({ text: "two", runs: 2, cost: 1 });
    expect(state.nodes.loop).toMatchObject({ status: "running", progress: "round 2 of 3" });
  });

  it("follows a step's helpers", () => {
    const helper = (news: object, id = "h1") => event("helper", { node: "a", id, news });
    const at = play(
      event("started", "a"),
      helper({ state: "started", name: "Read notes", task: "Read notes.txt" }),
      helper({ state: "doing", doing: "Reading notes.txt" }),
    );
    const one = { id: "h1", name: "Read notes", task: "Read notes.txt", answer: "" };
    expect(at.nodes.a.helpers).toEqual([{ ...one, doing: "Reading notes.txt", ok: null }]);

    const after = [
      helper({ state: "ended", ok: true, answer: "short" }),
      // The fuller answer comes second, and an empty one does not wipe it.
      helper({ state: "ended", ok: true, answer: "the whole answer" }),
      helper({ state: "ended", ok: true, answer: "" }),
      // Something that never started is not a helper.
      helper({ state: "doing", doing: "x" }, "other"),
    ].reduce(apply, at);
    expect(after.nodes.a.helpers).toEqual([{ ...one, doing: "", ok: true, answer: "the whole answer" }]);
    expect(after.log.map((line) => line.text)).toEqual([
      "a started",
      "a: helper Read notes started",
      "a: helper Read notes finished",
    ]);
  });

  it("keeps what a step is doing, until it writes or ends", () => {
    const at = play(event("started", "a"), event("doing", { node: "a", doing: "Reading report.docx" }));
    expect(at.nodes.a.doing).toBe("Reading report.docx");
    expect(apply(at, event("text", { node: "a", delta: "So" })).nodes.a.doing).toBeUndefined();
    expect(apply(at, finished("a", "done")).nodes.a.doing).toBeUndefined();
    expect(apply(at, event("failed", { node: "a", error: "no" })).nodes.a.doing).toBeUndefined();
    // The log says what happened to a step, not every file it opened.
    expect(at.log.map((line) => line.text)).toEqual(["a started"]);
  });

  it("keeps what a step was first given, in each round", () => {
    const given = (text: string) => event("given", { node: "a", text });
    const at = play(event("started", "a"), given("first task"), given("and then this"));
    expect(at.nodes.a.given).toBe("first task");
    const again = [finished("a", "x"), event("started", "a"), given("second task")].reduce(apply, at);
    expect(again.nodes.a.given).toBe("second task");
    expect(again.log.map((line) => line.text)).toEqual(["a started", "a finished", "a started again"]);
  });

  it("marks failures, skips and warnings", () => {
    const state = play(
      event("started", "a"),
      event("warning", { node: "a", message: "careful" }),
      event("failed", { node: "a", error: "no budget" }),
      event("skipped", "b"),
    );
    expect(state.nodes.a).toMatchObject({
      status: "failed",
      error: "no budget",
      warnings: ["careful"],
    });
    expect(state.nodes.b.status).toBe("skipped");
  });

  it("keeps a checkpoint until it is answered", () => {
    let state = play({
      type: "checkpoint",
      run: "r1",
      node: "ok",
      message: "Look",
      input: "draft",
      plan: true,
    });
    expect(state.checkpoints).toEqual([{ node: "ok", message: "Look", input: "draft", plan: true }]);
    state = answered(state, "ok");
    expect(state.checkpoints).toEqual([]);
  });

  it("ends, stopping whatever was still going", () => {
    const state = play(
      event("started", "a"),
      { type: "checkpoint", run: "r1", node: "ok", message: "", input: "", plan: false },
      { type: "done", run: "r1", status: "cancelled", cost_usd: null, error: null },
    );
    expect(state.status).toBe("cancelled");
    expect(state.nodes.a.status).toBe("stopped");
    expect(state.checkpoints).toEqual([]);
  });

  it("takes the final cost, which includes failed calls", () => {
    const state = play(finished("a", "x", 0.1), {
      type: "done",
      run: "r1",
      status: "failed",
      cost_usd: 0.7,
      error: null,
    });
    expect(state.cost).toBe(0.7);
  });

  it("ignores another run's updates", () => {
    const state = play(event("started", "a"), event("started", "b", "r2"));
    expect(Object.keys(state.nodes)).toEqual(["a"]);
  });
});

describe("the log of a run", () => {
  const timed = (...updates: Update[]) =>
    updates.reduce((state, update, at) => apply(state, update, 1000 + at), started());

  it("keeps a timed line for each thing that happened", () => {
    const state = timed(
      event("started", "a"),
      event("text", { node: "a", delta: "hi" }),
      event("warning", { node: "a", message: "careful" }),
      finished("a", "hi"),
      event("skipped", "b"),
      event("failed", { node: "c", error: "no luck" }),
      { type: "checkpoint", run: "r1", node: "d", message: "ok?", input: "", plan: false },
      { type: "done", run: "r1", status: "failed", cost_usd: 0.5, error: null },
    );
    expect(state.log).toEqual([
      { at: 1000, kind: "started", node: "a", text: "a started" },
      { at: 1002, kind: "warning", node: "a", text: "a: careful" },
      { at: 1003, kind: "done", node: "a", text: "a finished" },
      { at: 1004, kind: "skipped", node: "b", text: "b was skipped" },
      { at: 1005, kind: "failed", node: "c", text: "c failed" },
      { at: 1006, kind: "waiting", node: "d", text: "d is waiting for you" },
      { at: 1007, kind: "failed", text: "The run failed" },
    ]);
  });

  it("says which round a step is on, and does not repeat a progress line", () => {
    const state = timed(
      event("progress", { node: "l", message: "round 1 of 3" }),
      event("progress", { node: "l", message: "round 1 of 3" }),
      event("started", "a"),
      finished("a", "one"),
      event("started", "a"),
      event("progress", { node: "l", message: "round 2 of 3" }),
      { type: "done", run: "r1", status: "succeeded", cost_usd: 1, error: null },
    );
    expect(state.log.map((line) => line.text)).toEqual([
      "l: round 1 of 3",
      "a started",
      "a finished",
      "a started again",
      "l: round 2 of 3",
      "The run finished",
    ]);
  });

  // A question reaches the window by a shorter road than the events before it.
  it("keeps a question below what led up to it", () => {
    const ask: Update = { type: "checkpoint", run: "r1", node: "b", message: "ok?", input: "", plan: false };
    let state = apply(started(), event("started", "a"), 1000);
    state = apply(state, ask, 5000);
    state = apply(state, finished("a", "hi"), 5001);
    state = apply(state, event("started", "b"), 5002);
    expect(state.log.map((line) => line.text)).toEqual([
      "a started",
      "a finished",
      "b started",
      "b is waiting for you",
    ]);
    // What happens while the question stays open comes after it.
    state = apply(state, event("failed", { node: "c", error: "no" }), 9000);
    expect(state.log.at(-1)?.text).toBe("c failed");
  });

  it("ignores what belongs to another run", () => {
    expect(timed(event("started", "a"), event("started", "b", "r2")).log).toHaveLength(1);
  });
});

describe("a step kept from an earlier run", () => {
  const kept = play(event("kept", "a"), finished("a", "from before", 0), event("started", "b"));

  it("is done, says it was kept and costs nothing", () => {
    expect(kept.nodes.a).toMatchObject({ status: "done", kept: true, output: "from before", cost: 0 });
    expect(kept.log.map((line) => line.text)).toEqual(["a kept from the last run", "b started"]);
  });

  it("is not called kept once it runs for itself", () => {
    expect(apply(kept, event("started", "a")).nodes.a.kept).toBeFalsy();
  });
});
