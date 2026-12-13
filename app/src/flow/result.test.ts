import { describe, expect, test } from "vitest";
import { endNotice, explain, finalSteps, progress, resumeFrom, runNotice } from "./result";
import { apply, started } from "./runState";
import type { Graph } from "./types";

const graph = (ids: string[], edges: string[]): Graph => ({
  nodes: ids.map((id) => ({ id, type: "agent", prompt: "" })),
  edges,
});

describe("finalSteps", () => {
  test("the end of a line", () => {
    expect(finalSteps(graph(["a", "b", "c"], ["a -> b", "b -> c"]))).toEqual(["c"]);
  });

  test("every open end, in the order of the file", () => {
    expect(finalSteps(graph(["a", "b", "c"], ["a -> c", "a -> b"]))).toEqual(["b", "c"]);
  });
});

describe("explain", () => {
  test.each([
    ["could not find `claude`; install Claude Code, or set FLOWAGENT_CLAUDE to its path", "settings"],
    ["could not start claude: access denied", "settings"],
    ["Invalid API key · Please run /login", "login"],
    ["went over its budget", "limit"],
    ["`write` failed inside the loop: the budget is used up", "limit"],
    ["claude took longer than 900s and was stopped", "retry"],
    ["claude ended without a result (exit code 1): ", "retry"],
    ["API Error: 529 overloaded_error", "retry"],
    ["GitHub's limit for requests is used up; add a GitHub token (GITHUB_TOKEN, or Settings in the app), or wait 40s and try again", "token"],
  ])("%s", (message, fix) => {
    const found = explain(message);
    expect(found.fix).toBe(fix);
    expect(found.title).not.toBe(message);
  });

  test("anything else is shown as it is, with nothing to offer", () => {
    expect(explain("the teapot refused")).toEqual({ title: "the teapot refused" });
  });
});

describe("progress", () => {
  const steps = ["a", "b", "c"];
  const run = (...events: ["started" | "skipped", string][]) =>
    events.reduce(
      (state, [kind, data]) => apply(state, { type: "event", run: "1", event: { kind, data } }),
      started(),
    );

  test("starts at the first step", () => {
    expect(progress(run(), steps)).toEqual({ at: 1, of: 3 });
  });

  test("counts the steps that are over, and not those inside a repeat", () => {
    const state = run(["skipped", "a"], ["started", "b"], ["skipped", "inside"]);
    expect(progress(state, steps)).toEqual({ at: 2, of: 3 });
  });

  test("does not go past the last step", () => {
    const state = run(["skipped", "a"], ["skipped", "b"], ["skipped", "c"]);
    expect(progress(state, steps)).toEqual({ at: 3, of: 3 });
  });
});

describe("endNotice", () => {
  const over = { ...started(), status: "succeeded" as const, cost: 0.12 };

  test("says how a run went when it stops running", () => {
    expect(endNotice("running", over, "Hello")).toBe("Hello: finished, $0.12");
    expect(endNotice("running", { ...over, status: "failed" }, "Hello")).toBe(
      "Hello: failed, $0.12",
    );
  });

  test("says nothing when you stopped it, or when nothing just ended", () => {
    expect(endNotice("running", { ...over, status: "cancelled" }, "Hello")).toBeNull();
    expect(endNotice("succeeded", over, "Hello")).toBeNull();
    expect(endNotice(undefined, started(), "Hello")).toBeNull();
    expect(endNotice("running", null, "Hello")).toBeNull();
  });
});

describe("runNotice", () => {
  const over = { ...started(), status: "succeeded" as const, cost: 0.12 };

  test("says that a run finished, and what it cost", () => {
    expect(runNotice("running", over, "Weekly update")).toEqual({
      kind: "done",
      title: "Weekly update finished",
      text: "It cost $0.12.",
    });
  });

  test("says that a run failed, and where to look", () => {
    const failed = { ...over, status: "failed" as const };
    expect(runNotice("running", failed, "Weekly update")).toEqual({
      kind: "failed",
      title: "Weekly update failed",
      text: "Open the run to see what went wrong. It cost $0.12.",
    });
  });

  test("is no news when you stopped it, or when nothing just ended", () => {
    expect(runNotice("running", { ...over, status: "cancelled" }, "A")).toBeNull();
    expect(runNotice("succeeded", over, "A")).toBeNull();
    expect(runNotice(undefined, started(), "A")).toBeNull();
    expect(runNotice("running", null, "A")).toBeNull();
  });
});

describe("resumeFrom", () => {
  const steps = (...all: [string, string?, boolean?][]) =>
    all.map(([id, status, keepable]) => ({ id, status, keepable }));

  test("names the step that failed, when something before it can be kept", () => {
    expect(resumeFrom(steps(["a", "done"], ["b", "failed"], ["c", "skipped"]))).toBe("b");
  });

  test("names the step a stopped run had got to", () => {
    expect(resumeFrom(steps(["a", "done"], ["b", "stopped"], ["c"]))).toBe("b");
    expect(resumeFrom(steps(["a", "done"], ["b", "running"]))).toBe("b");
    expect(resumeFrom(steps(["a", "done"], ["c"]))).toBe("c");
  });

  test("names the outer step when one inside it failed", () => {
    const run = steps(["a", "done"], ["inner", "failed", false], ["again", "failed", false]);
    expect(resumeFrom(run)).toBe("again");
  });

  test("offers nothing when there is nothing to keep, or nothing left to do", () => {
    expect(resumeFrom(steps(["a", "failed"], ["b", "skipped"]))).toBeNull();
    expect(resumeFrom(steps(["ok", "done", false], ["b", "failed"]))).toBeNull();
    expect(resumeFrom(steps(["a", "done"], ["b", "done"]))).toBeNull();
  });
});
