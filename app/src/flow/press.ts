import type { api, Press, PressDone, Pressed } from "../api";
import type { Toast } from "../ui/kit/toast";

/** A press of a button in an app, from the question to the answer. */
export interface PressState extends Pressed {
  stage: "looking" | "asking" | "running" | "failed";
  press: Press | null;
  problem: string | null;
  /** The run's number, to stop it by. */
  run: string | null;
  /** Put away while it runs. */
  hidden: boolean;
  /** The app was closed while its flow runs. */
  closed?: boolean;
}

type Behind = Pick<
  typeof api,
  "appButtonPlan" | "appButtonRun" | "appButtonDecline" | "appButtonChoose" | "pickFlowFile" | "stopRun"
>;

const BUSY = "FlowAgent is still busy with another press.";

type Of = { app: string; ask: number };
const same = (a: Of, b: Of) => a.app === b.app && a.ask === b.ask;

/** Looks after one press at a time. `show` is given what to have on screen. */
export function pressDesk(
  api: Behind,
  tell: (toast: Toast) => void,
  show: (state: PressState | null) => void,
  picked: () => void = () => {},
) {
  let now: PressState | null = null;
  /** The person stopped the run, so its end is not news. */
  let stopped = false;

  const put = (next: PressState | null) => {
    now = next;
    show(next);
  };
  /** Changes the press on screen, if it is still that one. */
  const change = (of: Of, to: Partial<PressState>) => {
    if (now && same(now, of)) put({ ...now, ...to });
  };
  /** A run that gave no answer: on screen, or told of when it was put away. */
  const failed = (of: Of, problem: string) => {
    if (!now || !same(now, of)) return;
    if (stopped) return put(null);
    if (!now.hidden) return change(of, { stage: "failed", problem });
    tell({ kind: "error", text: `${now.press?.flowName ?? "The flow"}: ${problem}` });
    put(null);
  };

  return {
    pressed(press: Pressed) {
      // One that failed has had its answer, so it can be replaced.
      if (now && now.stage !== "failed") {
        void api.appButtonDecline(press.app, press.ask, BUSY);
        return;
      }
      stopped = false;
      put({ ...press, stage: "looking", press: null, problem: null, run: null, hidden: false });
      api.appButtonPlan(press.app, press.ask, press.button, press.text).then(
        (plan) => change(press, { press: plan, stage: "asking" }),
        (e) => {
          void api.appButtonDecline(press.app, press.ask, String(e));
          change(press, { stage: "failed", problem: String(e) });
        },
      );
    },

    cancel() {
      if (!now) return;
      void api.appButtonDecline(now.app, now.ask, null);
      put(null);
    },

    run(folder: string) {
      if (now?.stage !== "asking") return;
      const of = now;
      put({ ...of, stage: "running" });
      api.appButtonRun(of.app, of.ask, folder).then(
        (run) => change(of, { run }),
        (e) => failed(of, String(e)),
      );
    },

    stop() {
      if (!now?.run) return;
      stopped = true;
      void api.stopRun(now.run);
    },

    /** The window that pressed has been closed. */
    gone(of: Of) {
      if (!now || !same(now, of)) return;
      if (now.stage === "running") return put({ ...now, closed: true });
      // One that failed still offers to pick a flow.
      if (now.stage === "failed") return;
      tell({ kind: "info", text: `${now.press?.appName ?? "The app"} was closed, so nothing ran.` });
      put(null);
    },

    hide() {
      if (now) put({ ...now, hidden: true });
    },

    close() {
      put(null);
    },

    done(end: PressDone) {
      if (!now || !same(now, end)) return;
      if (end.error !== null) return failed(end, end.error);
      const flow = now.press?.flowName ?? "the flow";
      const app = now.press?.appName ?? "The app";
      tell(
        end.delivered
          ? { kind: "done", text: `${app} has the answer of ${flow}.` }
          : { kind: "info", text: `${flow} is done. ${app} was closed, so see its answer under Runs.` },
      );
      put(null);
    },

    /** Picks the flow for the button that was pressed. */
    pick() {
      if (!now) return;
      const of = now;
      api
        .pickFlowFile()
        .then(async (file) => {
          if (!file) return;
          await api.appButtonChoose(of.app, of.button, file);
          picked();
          tell({ kind: "done", text: `Picked. Press “${of.button}” in the app again.` });
          if (now && same(now, of)) put(null);
        })
        .catch((e) => change(of, { problem: String(e) }));
    },
  };
}
