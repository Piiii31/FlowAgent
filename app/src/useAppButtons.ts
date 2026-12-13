import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import { pressDesk, type PressState } from "./flow/press";
import { showToast } from "./ui/kit/toasts";

/** Listens for the buttons of apps. `picked` is told when a flow was picked. */
export function useAppButtons(picked: () => void) {
  const [state, setState] = useState<PressState | null>(null);
  const latest = useRef(picked);
  latest.current = picked;
  const [desk] = useState(() => pressDesk(api, showToast, setState, () => latest.current()));

  useEffect(() => {
    const listening = [
      api.onAppButton(desk.pressed),
      api.onAppButtonDone(desk.done),
      api.onAppButtonGone(desk.gone),
    ];
    return () => listening.forEach((one) => void one.then((stop) => stop()));
  }, [desk]);

  return { state, desk };
}
