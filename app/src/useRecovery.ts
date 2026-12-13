import { useEffect, useRef, useState } from "react";
import { api, type Recovery } from "./api";
import type { Flow } from "./flow/types";

/** Keeps a copy of unsaved work, and offers back the one a crash left behind. */
export function useRecovery(
  flow: Flow,
  path: string | null,
  dirty: boolean,
  onError: (error: unknown) => void,
) {
  /** `undefined` until we have looked. */
  const [found, setFound] = useState<Recovery | null | undefined>(undefined);
  const timer = useRef<number>(undefined);

  useEffect(() => {
    api.recoveryLoad().then(setFound, (e) => {
      onError(e);
      setFound(null);
    });
  }, [onError]);

  useEffect(() => {
    // Nothing is written or cleared before the person has had their say.
    if (found !== null) return;
    if (!dirty || flow.graph.nodes.length === 0) return void api.recoveryClear().catch(onError);
    timer.current = window.setTimeout(() => api.recoverySave(flow, path).catch(onError), 1000);
    return () => window.clearTimeout(timer.current);
  }, [flow, path, dirty, found, onError]);

  return {
    found: found ?? null,
    /** The offer has been answered. */
    settle: () => setFound(null),
    /** For leaving on purpose without saving. */
    forget: () => {
      window.clearTimeout(timer.current);
      return api.recoveryClear().catch(onError);
    },
  };
}
