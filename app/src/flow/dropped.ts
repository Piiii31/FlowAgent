// What a drop on the window means: one flow file is shown for review, and the rest is said aloud.

const FLOW_FILE = /\.(md|markdown)$/i;

export interface Dropped {
  /** The flow file to open, if any file was one. */
  path: string | null;
  /** Everything else that came with it. */
  left: string[];
}

export function dropped(paths: string[]): Dropped {
  const path = paths.find((p) => FLOW_FILE.test(p)) ?? null;
  return { path, left: paths.filter((p) => p !== path) };
}

const nameOf = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** A message for the drop, or `null` when showing the one file says it all. */
export function dropNotice(drop: Dropped): { kind: "error" | "info"; text: string } | null {
  if (!drop.path) {
    return { kind: "error", text: "FlowAgent opens flow files, which end in .md." };
  }
  const n = drop.left.length;
  if (n === 0) return null;
  const rest =
    n === 1 ? "1 other file was left out: drop it on its own." : `${n} other files were left out: drop them one at a time.`;
  return { kind: "info", text: `Showing ${nameOf(drop.path)}. ${rest}` };
}
