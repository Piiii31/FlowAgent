import { useCallback, useEffect, useState } from "react";
import { api, type ToolState } from "./api";
import type { Flow } from "./flow/types";

/**
 * Whether each program the flow carries is installed, and which of its values
 * are missing. Not told until it has been looked at, and looked at again when
 * the flow's programs change or `refresh` is called.
 */
export function useTools(flow: Flow) {
  const [states, setStates] = useState<ToolState[] | undefined>(undefined);
  const [again, setAgain] = useState(0);
  const tools = flow.meta.requires.tools ?? [];
  const key = JSON.stringify(tools);
  useEffect(() => {
    if (tools.length === 0) {
      setStates(undefined);
      return;
    }
    let live = true;
    api.flowTools(flow).then(
      (found) => live && setStates(found),
      () => {},
    );
    return () => {
      live = false;
    };
    // `flow` changes with every edit; its programs are what matters.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, again]);
  const refresh = useCallback(() => setAgain((n) => n + 1), []);
  return { states, refresh };
}
