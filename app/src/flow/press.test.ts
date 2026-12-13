import { describe, expect, it, vi } from "vitest";
import type { Press, Pressed } from "../api";
import { pressDesk, type PressState } from "./press";

const press: Press = {
  appName: "Customers",
  flowName: "Follow up",
  budgetUsd: 1,
  givenLimit: true,
  sends: "Ada",
  reaches: [],
  apps: [],
  permissions: [],
  auto: [],
  browser: [],
};
const pressed: Pressed = { app: "crm", ask: 41, button: "Write follow-up", text: "Ada" };

/** A desk with a stand-in for FlowAgent behind it. */
function desk() {
  const api = {
    appButtonPlan: vi.fn(async () => press),
    appButtonRun: vi.fn(async () => "run-1"),
    appButtonDecline: vi.fn(async () => {}),
    appButtonChoose: vi.fn(async () => {}),
    pickFlowFile: vi.fn(async (): Promise<string | null> => "D:/flows/follow.md"),
    stopRun: vi.fn(async () => true),
  };
  const toasts: { kind: string; text: string }[] = [];
  let state: PressState | null = null;
  const it = pressDesk(
    api,
    (toast) => toasts.push(toast),
    (next) => (state = next),
  );
  return { api, toasts, it, state: () => state };
}

const settled = () => new Promise((done) => setTimeout(done));

describe("a press of a button in an app", () => {
  it("is looked at, and shown before anything runs", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();

    expect(d.api.appButtonPlan).toHaveBeenCalledWith("crm", 41, "Write follow-up", "Ada");
    expect(d.state()).toMatchObject({ stage: "asking", press, app: "crm", ask: 41 });
    expect(d.api.appButtonRun).not.toHaveBeenCalled();
  });

  it("tells the app when the person says no", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();

    d.it.cancel();

    expect(d.api.appButtonDecline).toHaveBeenCalledWith("crm", 41, null);
    expect(d.state()).toBeNull();
  });

  it("runs on a yes, and says when the answer has gone back", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();
    d.it.run("D:/work");
    await settled();

    expect(d.api.appButtonRun).toHaveBeenCalledWith("crm", 41, "D:/work");
    expect(d.state()).toMatchObject({ stage: "running", run: "run-1" });

    d.it.stop();
    expect(d.api.stopRun).toHaveBeenCalledWith("run-1");

    d.it.done({ app: "crm", ask: 41, error: null, delivered: true });
    expect(d.state()).toBeNull();
    expect(d.toasts).toEqual([{ kind: "done", text: "Customers has the answer of Follow up." }]);
  });

  it("is over even when the end comes before the run's number", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();
    d.it.run("D:/work");
    d.it.done({ app: "crm", ask: 41, error: null, delivered: true });
    await settled();

    expect(d.state()).toBeNull();
  });

  it("says where the answer is when the app has been closed", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();
    d.it.run("D:/work");
    d.it.done({ app: "crm", ask: 41, error: null, delivered: false });

    expect(d.toasts).toEqual([
      { kind: "info", text: "Follow up is done. Customers was closed, so see its answer under Runs." },
    ]);
  });

  it("shows why a run failed, or says so when the question was put away", async () => {
    const shown = desk();
    shown.it.pressed(pressed);
    await settled();
    shown.it.run("D:/work");
    await settled();
    shown.it.done({ app: "crm", ask: 41, error: "a step failed", delivered: true });
    expect(shown.state()).toMatchObject({ stage: "failed", problem: "a step failed" });
    shown.it.close();
    expect(shown.state()).toBeNull();

    const hidden = desk();
    hidden.it.pressed(pressed);
    await settled();
    hidden.it.run("D:/work");
    await settled();
    hidden.it.hide();
    expect(hidden.state()).toMatchObject({ hidden: true, stage: "running" });
    hidden.it.done({ app: "crm", ask: 41, error: "a step failed", delivered: true });
    expect(hidden.state()).toBeNull();
    expect(hidden.toasts).toEqual([{ kind: "error", text: "Follow up: a step failed" }]);
  });

  it("is turned away while another one is waiting", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();

    d.it.pressed({ ...pressed, app: "shop", ask: 7 });
    await settled();

    expect(d.api.appButtonDecline).toHaveBeenCalledWith(
      "shop",
      7,
      "FlowAgent is still busy with another press.",
    );
    expect(d.api.appButtonPlan).toHaveBeenCalledTimes(1);
    expect(d.state()).toMatchObject({ app: "crm", ask: 41 });
  });

  it("tells both the person and the app why it cannot be asked", async () => {
    const d = desk();
    d.api.appButtonPlan.mockRejectedValueOnce("No flow is picked for it yet.");
    d.it.pressed(pressed);
    await settled();

    expect(d.api.appButtonDecline).toHaveBeenCalledWith("crm", 41, "No flow is picked for it yet.");
    expect(d.state()).toMatchObject({ stage: "failed", problem: "No flow is picked for it yet." });

    // The person picks one there and then.
    d.it.pick();
    await settled();
    expect(d.api.appButtonChoose).toHaveBeenCalledWith(
      "crm",
      "Write follow-up",
      "D:/flows/follow.md",
    );
    expect(d.state()).toBeNull();
    expect(d.toasts).toEqual([
      { kind: "done", text: "Picked. Press “Write follow-up” in the app again." },
    ]);
  });

  it("keeps the question when no flow is picked, and says why one does not fit", async () => {
    const d = desk();
    d.api.appButtonPlan.mockRejectedValueOnce("No flow is picked.");
    d.it.pressed(pressed);
    await settled();

    d.api.pickFlowFile.mockResolvedValueOnce(null);
    d.it.pick();
    await settled();
    expect(d.api.appButtonChoose).not.toHaveBeenCalled();
    expect(d.state()).toMatchObject({ stage: "failed" });

    d.api.appButtonChoose.mockRejectedValueOnce("This flow stops part way.");
    d.it.pick();
    await settled();
    expect(d.state()).toMatchObject({ problem: "This flow stops part way." });
  });

  it("is taken down when the app's window is closed", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();

    d.it.gone({ app: "crm", ask: 40 });
    expect(d.state()).toMatchObject({ stage: "asking" });
    d.it.gone({ app: "crm", ask: 41 });

    expect(d.state()).toBeNull();
    expect(d.toasts).toEqual([{ kind: "info", text: "Customers was closed, so nothing ran." }]);
    // Nothing is told to a window that is not there.
    expect(d.api.appButtonDecline).not.toHaveBeenCalled();
  });

  it("goes on running when the window is closed, and says where the answer will be", async () => {
    const d = desk();
    d.it.pressed(pressed);
    await settled();
    d.it.run("D:/work");
    await settled();

    d.it.gone({ app: "crm", ask: 41 });

    expect(d.state()).toMatchObject({ stage: "running", closed: true });
    expect(d.api.stopRun).not.toHaveBeenCalled();
    d.it.done({ app: "crm", ask: 41, error: null, delivered: false });
    expect(d.state()).toBeNull();
  });

  it("says why a run could not start", async () => {
    const d = desk();
    d.api.appButtonRun.mockRejectedValueOnce("Claude Code was not found.");
    d.it.pressed(pressed);
    await settled();
    d.it.run("D:/work");
    await settled();

    expect(d.state()).toMatchObject({ stage: "failed", problem: "Claude Code was not found." });
  });
});
