import { useSyncExternalStore } from "react";

/** Whether the window is at most this wide, kept up to date. */
export function useNarrow(width: number) {
  const query = `(max-width: ${width}px)`;
  return useSyncExternalStore(
    (changed) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", changed);
      return () => media.removeEventListener("change", changed);
    },
    () => window.matchMedia(query).matches,
  );
}
