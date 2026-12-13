import { useEffect, useRef, useState } from "react";
import { api, type RunRequest } from "./api";
import { answered, apply, started, type RunState } from "./flow/runState";

/** The run shown under the canvas. */
export function useRun(onError: (error: unknown) => void) {
  const [run, setRun] = useState<RunState | null>(null);
  /** Runs we have stopped listening to. */
  const stale = useRef(new Set<string>());

  useEffect(() => {
    const listening = api.onRunUpdate((update) => {
      if (stale.current.has(update.run)) return;
      const at = Date.now();
      setRun((state) => state && apply(state, update, at));
    });
    return () => void listening.then((stop) => stop());
  }, []);

  const forget = () => {
    if (run?.id) stale.current.add(run.id);
  };

  const close = () => {
    forget();
    setRun(null);
  };

  const start = async (request: RunRequest) => {
    forget();
    setRun(started());
    try {
      const id = await api.startRun(request);
      setRun((state) => state && { ...state, id: state.id ?? id });
    } catch (e) {
      setRun(null);
      onError(e);
    }
  };

  const answer = (node: string, text: string | null) => {
    if (!run?.id) return;
    api.answerCheckpoint(run.id, node, text).catch(onError);
    setRun((state) => state && answered(state, node));
  };

  const stop = () => {
    if (run?.id) api.stopRun(run.id).catch(onError);
  };

  return { run, running: run?.status === "running", start, answer, stop, close };
}
