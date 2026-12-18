import { useEffect, useState } from "react";
import { api, type RunRecord } from "./api";

/**
 * The latest runs, newest first, for the list in the sidebar. They are read again when
 * `when` changes: a run started or ended, or the person went to another screen.
 */
export function useRecentRuns(when: unknown, most = 12): RunRecord[] {
  const [runs, setRuns] = useState<RunRecord[]>([]);
  useEffect(() => {
    let current = true;
    api.historyList().then(
      (list) => current && setRuns(list.slice(0, most)),
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [when, most]);
  return runs;
}
