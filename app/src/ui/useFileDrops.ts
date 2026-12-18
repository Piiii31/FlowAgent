import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { dropTarget } from "../flow/files";
import type { InputKind } from "../flow/types";

interface Question {
  name: string;
  kind: InputKind;
}

/** The name of the drop box under a point on the window, in the window's own pixels. */
function boxAt(position: { x: number; y: number }): string | null {
  const scale = window.devicePixelRatio || 1;
  const found = document.elementFromPoint(position.x / scale, position.y / scale);
  return found?.closest("[data-drop-input]")?.getAttribute("data-drop-input") ?? null;
}

/**
 * Files dropped on the window answer the questions of an open dialog. Gives back what is
 * being dragged over the window, or null when nothing is. The window sends paths, which a
 * web page cannot get from its own drop events.
 */
export function useFileDrops(
  inputs: Question[],
  setValues: Dispatch<SetStateAction<Record<string, string>>>,
): { over: string | null } | null {
  const [drag, setDrag] = useState<{ over: string | null } | null>(null);
  const questions = useRef(inputs);
  questions.current = inputs;

  useEffect(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") return setDrag(null);
      if (payload.type === "enter" || payload.type === "over") {
        return setDrag({ over: boxAt(payload.position) });
      }
      setDrag(null);
      const over = boxAt(payload.position);
      setValues((now) => {
        let next = now;
        payload.paths.forEach((path, n) => {
          const target = dropTarget(questions.current, next, path, n === 0 ? over : null);
          if (target) next = { ...next, [target]: path };
        });
        return next;
      });
    });
    return () => void listening.then((stop) => stop());
  }, [setValues]);

  return drag;
}
