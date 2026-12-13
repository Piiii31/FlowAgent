// What a person has to be told, in red, before a flow runs.

import type { Description } from "../api";

export function risks(
  found: Pick<Description, "auto" | "browser">,
  /** Whether it will run later, by itself. */
  scheduled = false,
): string[] {
  const lines = [];
  if (found.auto.length > 0) {
    lines.push(
      `Auto mode (${found.auto.join(", ")}): Claude chooses its own tools there. It can do more than the flow lists.`,
    );
  }
  if (found.browser.length > 0) {
    lines.push(
      `Your browser (${found.browser.join(", ")}): it opens pages, clicks and types, signed in as you.`,
    );
  }
  if (scheduled && lines.length > 0) lines.push("A scheduled run does this with nobody watching.");
  return lines;
}
