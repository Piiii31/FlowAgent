// What a drop on the window means: one flow file is shown for review, n8n workflow files are read, and the rest is said aloud.

const FLOW_FILE = /\.(md|markdown)$/i;
const N8N_FILE = /\.json$/i;

export interface Dropped {
  /** The flow file to open, if any file was one. */
  path: string | null;
  /** n8n workflow files, taken only when no flow file came with them. */
  n8n: string[];
  /** Everything else that came with it. */
  left: string[];
}

export function dropped(paths: string[]): Dropped {
  const path = paths.find((p) => FLOW_FILE.test(p)) ?? null;
  const n8n = path ? [] : paths.filter((p) => N8N_FILE.test(p));
  return { path, n8n, left: paths.filter((p) => p !== path && !n8n.includes(p)) };
}

const nameOf = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** A message for the drop, or `null` when showing the file or files says it all. */
export function dropNotice(drop: Dropped): { kind: "error" | "info"; text: string } | null {
  if (!drop.path && drop.n8n.length === 0) {
    return { kind: "error", text: "Noon opens flow files (.md) and n8n workflow files (.json)." };
  }
  const n = drop.left.length;
  if (n === 0) return null;
  if (!drop.path) {
    const files = drop.n8n.length === 1 ? "1 n8n file" : `${drop.n8n.length} n8n files`;
    return {
      kind: "info",
      text: `Reading ${files}. ${n === 1 ? "1 other file was left out." : `${n} other files were left out.`}`,
    };
  }
  const rest =
    n === 1 ? "1 other file was left out: drop it on its own." : `${n} other files were left out: drop them one at a time.`;
  return { kind: "info", text: `Showing ${nameOf(drop.path)}. ${rest}` };
}
