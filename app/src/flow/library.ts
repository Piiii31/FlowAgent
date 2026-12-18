// The list of the flows the person saved.

import type { SavedFlow } from "../api";

/** The flows whose name, words or folder hold every word typed. All of them for no words. */
export function onlyMatching(flows: SavedFlow[], text: string): SavedFlow[] {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return flows;
  return flows.filter((flow) => {
    const hay = `${flow.name} ${flow.description} ${flow.path}`.toLowerCase();
    return words.every((word) => hay.includes(word));
  });
}
