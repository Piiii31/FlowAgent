import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { useEffect, useRef } from "react";
import { endNotice, limitNotice, runNotice } from "./flow/result";
import type { RunState, RunStatus } from "./flow/runState";
import { showNotice } from "./ui/kit/notices";

/** The system's own notification, for someone who looked away. */
export async function notifyTheSystem(body: string) {
  // Someone looking at the window can see that it ended, and has the notice there.
  if (await getCurrentWindow().isFocused()) return;
  if (!(await isPermissionGranted()) && (await requestPermission()) !== "granted") return;
  sendNotification({ title: "FlowAgent", body });
}

/**
 * Tells someone that their run ended: with a notice that slides in from the top of
 * the window, and, if they looked away, with the system's own notification too.
 * `onOpen` takes them to the answer.
 */
export function useDoneNotice(
  run: RunState | null,
  name: string,
  wanted: boolean,
  onOpen: () => void,
) {
  const before = useRef<RunStatus | undefined>(undefined);
  const limits = useRef(0);
  const open = useRef(onOpen);
  open.current = onOpen;
  useEffect(() => {
    const notice = runNotice(before.current, run, name);
    const said = endNotice(before.current, run, name);
    const stuck = limitNotice(limits.current, run, name);
    before.current = run?.status;
    limits.current = run?.limits.length ?? 0;
    if (!wanted) return;
    if (stuck) {
      showNotice({ ...stuck, action: { label: "See the run", run: () => open.current() } });
      const what = run?.limits[0]?.spend ? "its spending limit" : "a limit";
      void notifyTheSystem(`${name}: reached ${what}, waiting for you`).catch(console.warn);
    }
    if (notice) {
      showNotice({
        ...notice,
        action: { label: notice.kind === "done" ? "Read the answer" : "See the run", run: () => open.current() },
      });
    }
    // A notification that cannot be shown is not worth an error on screen.
    if (said) void notifyTheSystem(said).catch(console.warn);
  }, [run, name, wanted]);
}
