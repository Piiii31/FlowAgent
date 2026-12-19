import { describe, expect, it } from "vitest";
import { EMPTY_CHAT, type Chat } from "./chat";
import { conversationOf, remember, storedConversations, type Conversation } from "./talks";

const chat = (more: Partial<Chat>): Chat => ({
  ...EMPTY_CHAT,
  folder: "C:/work",
  session: "s1",
  items: [{ type: "you", text: "Explain this folder\nplease" }],
  ...more,
});
const one = (id: string, at = 1): Conversation => ({
  id,
  folder: "C:/work",
  title: id,
  at,
  cost: 0,
  used: 0,
  window: null,
  items: [],
});

describe("a conversation worth keeping", () => {
  it("is named after its first message", () => {
    expect(conversationOf(chat({ cost: 0.2 }), 5)).toMatchObject({
      id: "s1",
      title: "Explain this folder",
      at: 5,
      cost: 0.2,
    });
  });

  it("is not kept before Claude has started it, or with nothing said", () => {
    expect(conversationOf(chat({ session: null }), 5)).toBe(null);
    expect(conversationOf(chat({ items: [] }), 5)).toBe(null);
  });

  it("is saved without what files held", () => {
    const saved = conversationOf(
      chat({
        items: [
          { type: "you", text: "write it" },
          {
            type: "ask",
            id: "a",
            tool: "Write",
            summary: "x.txt",
            input: { file_path: "x.txt", content: "secret" },
            risky: false,
            wants: [],
            answer: "allowed",
          },
        ],
      }),
      5,
    )!;

    expect(JSON.stringify(saved)).not.toContain("secret");
    expect(saved.items[1]).toEqual({ type: "note", tone: "quiet", text: "Allowed: write a file x.txt" });
  });
});

describe("the list of past conversations", () => {
  it("puts the latest first and replaces the one it already had", () => {
    const list = remember(remember([one("a"), one("b")], one("c", 3)), one("b", 4));

    expect(list.map((c) => c.id)).toEqual(["b", "c", "a"]);
  });

  it("keeps twenty", () => {
    let list: Conversation[] = [];
    for (let i = 0; i < 25; i++) list = remember(list, one(`s${i}`, i));

    expect(list).toHaveLength(20);
    expect(list[0].id).toBe("s24");
  });

  it("reads back only what is shaped like a conversation", () => {
    expect(storedConversations(JSON.stringify([one("a"), { id: 2 }, null]))).toEqual([one("a")]);
    expect(storedConversations("not json")).toEqual([]);
    expect(storedConversations(null)).toEqual([]);
  });
});
