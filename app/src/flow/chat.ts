// The conversation with Claude, as the window shows it. Rust runs it and sends
// what happens; this keeps the transcript.

export type ChatMode = "ask" | "edits" | "plan" | "auto";

/** The same shapes as Rust's `ChatUpdate`. */
export type ChatUpdate =
  | { kind: "text"; text: string }
  | { kind: "tool"; id: string; name: string; summary: string }
  | { kind: "toolDone"; id: string; ok: boolean }
  | {
      kind: "ask";
      id: string;
      tool: string;
      summary: string;
      input: Record<string, unknown>;
      /** An edit outside the folder or to what decides what may run in it. */
      risky: boolean;
    }
  | { kind: "done"; costUsd: number; error: string | null; stopped: boolean }
  /** The id that continues this conversation later. */
  | { kind: "session"; id: string }
  /** How many tokens the conversation takes now. */
  | { kind: "context"; used: number }
  /** How many the model can hold. */
  | { kind: "window"; size: number }
  | { kind: "remote"; on: boolean; url: string | null; folder: string; error: string | null }
  /** Typed on another device while Remote Control is on. */
  | { kind: "heard"; text: string }
  /** A question that was answered on another device. */
  | { kind: "withdrawn"; id: string };

type Asked = Extract<ChatUpdate, { kind: "ask" }>;

/** The flow a message was written about. */
export interface About {
  name: string;
  path: string | null;
}

export type ChatItem =
  | { type: "you"; text: string; about?: About; elsewhere?: boolean }
  | { type: "claude"; text: string }
  | { type: "tool"; id: string; name: string; summary: string; state: "running" | "ok" | "failed" }
  | (Omit<Asked, "kind"> & {
      type: "ask";
      answer: "allowed" | "denied" | "unanswered" | "elsewhere" | null;
    })
  | { type: "note"; tone: "bad" | "quiet"; text: string };

/** A message written while Claude was busy. `about` says which flow goes with it. */
export interface Queued {
  text: string;
  about?: About;
}

export interface Chat {
  /** The folder this conversation is about. */
  folder: string;
  items: ChatItem[];
  busy: boolean;
  /** What the whole conversation has cost. */
  cost: number;
  session: string | null;
  /** Tokens the conversation takes, and how many the model holds. */
  used: number;
  window: number | null;
  queue: Queued[];
  remote: { state: "off" | "connecting" | "on"; url: string | null };
}

export const EMPTY_CHAT: Chat = {
  folder: "",
  items: [],
  busy: false,
  cost: 0,
  session: null,
  used: 0,
  window: null,
  queue: [],
  remote: { state: "off", url: null },
};

/** What is brought back of an earlier conversation. */
export interface Resumed {
  id: string;
  folder: string;
  items: ChatItem[];
  cost: number;
  used: number;
  window: number | null;
}

export type ChatAction =
  | { type: "said"; text: string; folder: string; about?: About }
  | { type: "update"; update: ChatUpdate }
  | { type: "answered"; id: string; allowed: boolean }
  /** The message could not be sent at all. */
  | { type: "failed"; error: string }
  | { type: "queued"; message: Queued }
  | { type: "unqueued"; at: number }
  | { type: "resumed"; conversation: Resumed }
  | { type: "remoteAsked"; folder: string }
  | { type: "cleared" };

export function chatReducer(chat: Chat, action: ChatAction): Chat {
  switch (action.type) {
    case "cleared":
      return EMPTY_CHAT;
    case "said": {
      // Another folder is another conversation, as it is in Rust.
      const same = chat.folder === action.folder ? chat : EMPTY_CHAT;
      const said: ChatItem = { type: "you", text: action.text };
      if (action.about) said.about = action.about;
      return { ...same, folder: action.folder, items: [...same.items, said], busy: true };
    }
    case "failed":
      return {
        ...chat,
        busy: false,
        items: [...chat.items, { type: "note", tone: "bad", text: action.error }],
      };
    case "answered": {
      const answer = action.allowed ? ("allowed" as const) : ("denied" as const);
      const items = chat.items.map((item) =>
        item.type === "ask" && item.id === action.id ? { ...item, answer } : item,
      );
      return { ...chat, items };
    }
    case "queued":
      return { ...chat, queue: [...chat.queue, action.message] };
    case "unqueued":
      return { ...chat, queue: chat.queue.filter((_, at) => at !== action.at) };
    case "resumed": {
      const { id, folder, items, cost, used, window } = action.conversation;
      return { ...EMPTY_CHAT, session: id, folder, items, cost, used, window };
    }
    case "remoteAsked":
      return { ...chat, folder: action.folder, remote: { state: "connecting", url: null } };
    case "update":
      return hear(chat, action.update);
  }
}

function hear(chat: Chat, update: ChatUpdate): Chat {
  // News of the connection, and of another device, may come before anything is said here.
  if (update.kind === "remote") {
    const remote = { state: update.on ? ("on" as const) : ("off" as const), url: update.url };
    const items = update.error
      ? [...chat.items, { type: "note" as const, tone: "bad" as const, text: update.error }]
      : chat.items;
    // An "off" may be late news of a conversation already let go; a turn that was cut short
    // has said so with "done" before it.
    const folder = update.on ? update.folder : chat.folder;
    return { ...chat, folder, remote, items };
  }
  if (update.kind === "heard") {
    const items: ChatItem[] = [...chat.items, { type: "you", text: update.text, elsewhere: true }];
    return { ...chat, items, busy: true };
  }
  // Late news of a conversation that was cleared has nowhere to go. With Remote Control
  // on, the conversation has its id before anything is said here.
  const connected = update.kind === "session" && chat.remote.state !== "off";
  if (!chat.items.length && !connected) return chat;

  const add = (item: ChatItem) => ({ ...chat, items: [...chat.items, item] });
  switch (update.kind) {
    case "session":
      return { ...chat, session: update.id };
    case "context":
      return { ...chat, used: update.used };
    case "window":
      return { ...chat, window: update.size };
    case "text": {
      const last = chat.items.at(-1);
      if (last?.type !== "claude") return add({ type: "claude", text: update.text });
      const grown = { type: "claude" as const, text: last.text + update.text };
      return { ...chat, items: [...chat.items.slice(0, -1), grown] };
    }
    case "tool": {
      const { id, name, summary } = update;
      return add({ type: "tool", id, name, summary, state: "running" });
    }
    case "toolDone":
      return {
        ...chat,
        items: chat.items.map((item) =>
          item.type === "tool" && item.id === update.id
            ? { ...item, state: update.ok ? "ok" : "failed" }
            : item,
        ),
      };
    case "ask": {
      const { kind: _, ...asked } = update;
      return add({ type: "ask", ...asked, answer: null });
    }
    case "withdrawn":
      return {
        ...chat,
        items: chat.items.map((item) =>
          item.type === "ask" && item.id === update.id && item.answer === null
            ? { ...item, answer: "elsewhere" }
            : item,
        ),
      };
    case "done": {
      const items = chat.items.map((item): ChatItem => {
        if (item.type === "ask" && item.answer === null) return { ...item, answer: "unanswered" };
        if (item.type === "tool" && item.state === "running") return { ...item, state: "failed" };
        return item;
      });
      if (update.error) items.push({ type: "note", tone: "bad", text: update.error });
      if (update.stopped) items.push({ type: "note", tone: "quiet", text: "Stopped." });
      return { ...chat, items, busy: false, cost: chat.cost + update.costUsd };
    }
  }
}

const ACTS: Record<string, string> = {
  Bash: "run a command",
  PowerShell: "run a command",
  Write: "write a file",
  Edit: "change a file",
  NotebookEdit: "change a notebook",
  Read: "read a file",
  Glob: "look for files",
  Grep: "search in files",
  WebFetch: "open a web page",
  WebSearch: "search the web",
};

/** What Claude asks to do, to finish "Claude wants to …". */
export function askWords(tool: string): string {
  if (tool.startsWith("mcp__claude-in-chrome__")) return "use your Chrome";
  return ACTS[tool] ?? `use ${tool}`;
}
