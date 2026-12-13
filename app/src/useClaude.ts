import { useEffect, useState } from "react";
import { api } from "./api";
import type { ClaudeStatus } from "./flow/claude";

/** Asks again when `chosen` changes. `undefined` means the settings are still unread. */
export function useClaude(chosen: string | null | undefined) {
  const [status, setStatus] = useState<ClaudeStatus | null>(null);
  const [round, setRound] = useState(0);

  useEffect(() => {
    if (chosen === undefined) return;
    let live = true;
    setStatus(null);
    api.claudeCheck().then(
      (found) => live && setStatus(found),
      (e) => live && setStatus({ state: "broken", message: String(e) }),
    );
    return () => {
      live = false;
    };
  }, [chosen, round]);

  return { status, check: () => setRound((n) => n + 1) };
}
