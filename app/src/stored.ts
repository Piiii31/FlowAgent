import { useState } from "react";

export const flagFrom = (raw: string | null, fallback: boolean): boolean =>
  raw === "true" ? true : raw === "false" ? false : fallback;

/** An on/off choice that is still there the next time the app opens. */
export function useStoredFlag(key: string, fallback: boolean): [boolean, (on: boolean) => void] {
  const [on, setOn] = useState(() => flagFrom(localStorage.getItem(key), fallback));
  return [
    on,
    (next) => {
      localStorage.setItem(key, String(next));
      setOn(next);
    },
  ];
}
