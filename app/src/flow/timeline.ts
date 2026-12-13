// A value with the ones before it, for undo and redo.

const KEPT = 100;
/** Edits to the same thing closer together than this are one step. */
const PAUSE = 1000;

export interface Timeline<T> {
  past: T[];
  present: T;
  future: T[];
  /** What the last edit changed, and when, for running quick ones together. */
  key?: string;
  at?: number;
}

export function begin<T>(present: T): Timeline<T> {
  return { past: [], present, future: [] };
}

export function record<T>(line: Timeline<T>, next: T, key?: string, at?: number): Timeline<T> {
  if (next === line.present) return line;
  const together =
    key !== undefined && key === line.key && at !== undefined && at - (line.at ?? 0) <= PAUSE;
  const past = together ? line.past : [...line.past, line.present].slice(-KEPT);
  return { past, present: next, future: [], key, at };
}

export function undo<T>(line: Timeline<T>): Timeline<T> {
  if (line.past.length === 0) return line;
  return {
    past: line.past.slice(0, -1),
    present: line.past[line.past.length - 1],
    future: [line.present, ...line.future],
  };
}

export function redo<T>(line: Timeline<T>): Timeline<T> {
  if (line.future.length === 0) return line;
  const [present, ...future] = line.future;
  return { past: [...line.past, line.present], present, future };
}
