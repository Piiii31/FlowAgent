import { createContext, useContext } from "react";

/**
 * The dialog around a list, a menu or a hint. A modal dialog is drawn above the whole
 * page, so what opens from inside one has to be drawn inside it: drawn on the page, it
 * opens behind the dialog and cannot be pressed.
 */
export const DialogLayer = createContext<HTMLElement | null>(null);

/** Where the Portal of what opens goes, and how its Positioner places it. */
export function useLayer() {
  const dialog = useContext(DialogLayer);
  return {
    // Nothing means the page. `null` would tell the portal to wait for a place.
    container: dialog ?? undefined,
    // A dialog scrolls what it holds: fixed, the list is not cut off at its edge.
    positionMethod: dialog ? ("fixed" as const) : ("absolute" as const),
  };
}
