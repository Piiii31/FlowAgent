import { useSyncExternalStore } from "react";

/** An answer is read formatted, or as the Markdown it was written in. */
export type Reading = "preview" | "markdown";

const KEY = "flowagent.reading";

export const readingFrom = (raw: string | null): Reading => (raw === "markdown" ? "markdown" : "preview");

const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The choice is kept for every answer on the screen, and for the next time. */
export function useReading(): [Reading, (reading: Reading) => void] {
  const reading = useSyncExternalStore(
    subscribe,
    () => readingFrom(localStorage.getItem(KEY)),
    () => "preview" as const,
  );
  const choose = (next: Reading) => {
    localStorage.setItem(KEY, next);
    listeners.forEach((listener) => listener());
  };
  return [reading, choose];
}
