import { useEffect, useState } from "react";
import { panelLimits, panelWidth, storedPanelWidth } from "./flow/dock";

const KEY = "flowagent.sideWidth";

/** How wide the right-hand panel is: as dragged and remembered, within what the window has room for. */
export function useSideWidth(paletteOpen: boolean) {
  const [chosen, setChosen] = useState(() => storedPanelWidth(localStorage.getItem(KEY)));
  const [workspace, setWorkspace] = useState<HTMLDivElement | null>(null);
  const [room, setRoom] = useState({ space: 0, left: 0, shown: 0 });

  useEffect(() => {
    if (!workspace) return;
    const wide = (selector: string) => workspace.querySelector<HTMLElement>(selector)?.offsetWidth ?? 0;
    const measure = () => {
      // The space around the columns and between them is not for the panel either.
      const gap = parseFloat(getComputedStyle(workspace).paddingLeft) || 0;
      const palette = wide(".slot-left > *");
      setRoom({
        space: workspace.clientWidth - 3 * gap,
        left: palette ? palette + gap : 0,
        shown: wide(".slot-right > .inspector"),
      });
    };
    const watching = new ResizeObserver(measure);
    watching.observe(workspace);
    workspace.querySelectorAll(".slot > *").forEach((part) => watching.observe(part));
    measure();
    return () => watching.disconnect();
  }, [workspace]);

  const left = paletteOpen ? room.left : 0;
  const width = room.space ? panelWidth(chosen, room.space, left) : chosen;

  return {
    /** Goes on the element that holds the columns. */
    ref: setWorkspace,
    /** `null` leaves the width to the style sheet. */
    width,
    /** What the panel measures now. */
    shown: width ?? room.shown,
    limits: panelLimits(room.space, left),
    set: (next: number | null) => {
      if (next === null) localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, String(Math.round(next)));
      setChosen(next === null ? null : Math.round(next));
    },
  };
}
