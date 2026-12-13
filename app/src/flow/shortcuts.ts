// The keys that do something, in one place so the help can list the same ones.

export type Shortcut =
  | "new"
  | "open"
  | "save"
  | "undo"
  | "redo"
  | "run"
  | "settings"
  | "find"
  | "all"
  | "edit"
  | "help";

interface Keys {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

const WITH_CTRL: Record<string, Shortcut> = {
  n: "new",
  o: "open",
  s: "save",
  z: "undo",
  y: "redo",
  enter: "run",
  ",": "settings",
  k: "find",
  a: "all",
  e: "edit",
};

/** `typing` means a text field has the keys: it keeps its own undo, select all and "?". */
export function shortcut(event: Keys, typing: boolean): Shortcut | null {
  const key = event.key.toLowerCase();
  let found: Shortcut | undefined;
  if (event.ctrlKey || event.metaKey) {
    if (!event.shiftKey) found = WITH_CTRL[key];
    else if (key === "z") found = "redo";
  } else if (key === "f1") found = "help";
  else if (key === "?") found = "help";
  if (typing && (found === "undo" || found === "redo" || found === "all" || event.key === "?"))
    return null;
  return found ?? null;
}

/** What the help lists. A test holds each of these keys to what it claims. */
export const SHORTCUTS: { name: Shortcut; keys: string[]; does: string }[] = [
  { name: "new", keys: ["Ctrl+N"], does: "Start an empty flow" },
  { name: "open", keys: ["Ctrl+O"], does: "Open a flow file" },
  { name: "save", keys: ["Ctrl+S"], does: "Save the flow" },
  { name: "run", keys: ["Ctrl+Enter"], does: "Run the flow" },
  { name: "edit", keys: ["Ctrl+E"], does: "Ask Claude to change the flow" },
  { name: "undo", keys: ["Ctrl+Z"], does: "Undo" },
  { name: "redo", keys: ["Ctrl+Y", "Ctrl+Shift+Z"], does: "Redo" },
  { name: "find", keys: ["Ctrl+K"], does: "Search the steps you can add" },
  { name: "all", keys: ["Ctrl+A"], does: "Select every step on the canvas" },
  { name: "settings", keys: ["Ctrl+,"], does: "Open Settings" },
  { name: "help", keys: ["F1", "?"], does: "Open this help" },
];