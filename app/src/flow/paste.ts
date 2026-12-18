/** Whether text is a flow file: front matter at the top that names the format. */
export function looksLikeFlow(text: string): boolean {
  const front = /^\s*---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/.exec(text);
  return front !== null && /^flowagent:\s*\d/m.test(front[1]);
}

/**
 * Whether text is an n8n workflow as n8n copies it: JSON with a list of nodes
 * and their connections, on its own, wrapped as `{ "workflow": ... }`, or in a list.
 */
export function looksLikeN8n(text: string): boolean {
  const trimmed = text.replace(/^\uFEFF/, "").trim();
  if (!trimmed.startsWith("{") && !trimmed.startsWith("[")) return false;
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch {
    return false;
  }
  const shaped = (v: unknown): boolean => {
    const outer = v as { workflow?: unknown } | null;
    const inner = (outer && typeof outer === "object" && outer.workflow !== undefined ? outer.workflow : v) as {
      nodes?: unknown;
      connections?: unknown;
    } | null;
    return !!inner && typeof inner === "object" && Array.isArray(inner.nodes) && inner.connections !== undefined;
  };
  return Array.isArray(value) ? value.length > 0 && value.every(shaped) : shaped(value);
}

