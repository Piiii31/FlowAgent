import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { SparkleDuo as Sparkle } from "./icons";
import { Palette, sought, stepGroups } from "./Palette";

const ask = () => {
  const onPreset = vi.fn();
  const onAdd = vi.fn();
  const onAddFlow = vi.fn();
  return { onPreset, onAdd, onAddFlow, groups: stepGroups(onPreset, onAdd, onAddFlow) };
};

describe("the steps that can be added", () => {
  it("come in three groups, AI first, then tools, then the steps that shape a flow", () => {
    const { groups } = ask();
    expect(groups.map((g) => g.id)).toEqual(["ai", "tools", "flow"]);
    expect(groups.map((g) => g.title)).toEqual(["AI steps", "Tools & connectors", "Flow control"]);
  });

  it("list every card once, with the assistant as the one to start with", () => {
    const { groups } = ask();
    const keys = groups.flatMap((g) => g.cards.map((c) => c.key));
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys).toEqual(
      expect.arrayContaining(["assistant", "code", "debate", "search", "files", "parallel", "split", "merge", "loop", "approval", "output", "flow"]),
    );
    expect(groups[0].cards[0]).toMatchObject({ key: "assistant", featured: true });
  });

  it("run the right action when one is picked", () => {
    const { groups, onPreset, onAdd, onAddFlow } = ask();
    const card = (key: string) => groups.flatMap((g) => g.cards).find((c) => c.key === key)!;
    card("search").pick();
    expect(onPreset).toHaveBeenCalledWith(expect.objectContaining({ id: "search" }));
    card("loop").pick();
    expect(onAdd).toHaveBeenCalledWith("loop");
    card("flow").pick();
    expect(onAddFlow).toHaveBeenCalledOnce();
  });

  it("make room for steps that came with a flow, in the group they say", () => {
    const extra = { key: "x", name: "Send to Telegram", about: "", icon: Sparkle, tone: "lime" as const, pick: () => {} };
    const groups = stepGroups(vi.fn(), vi.fn(), vi.fn(), { tools: [extra] });
    expect(groups[1].cards.map((c) => c.key)).toContain("x");
    expect(groups[0].cards.map((c) => c.key)).not.toContain("x");
  });

  it("are found by name or by what they say", () => {
    const { groups } = ask();
    const all = groups.flatMap((g) => g.cards);
    expect(sought(all, "approval").map((c) => c.key)).toContain("approval");
    expect(sought(all, "web").map((c) => c.key)).toContain("search");
    expect(sought(all, "zzz")).toEqual([]);
  });
});

describe("the Add a step panel", () => {
  const html = renderToStaticMarkup(
    <Palette onPreset={vi.fn()} onAdd={vi.fn()} onAddFlow={vi.fn()} onTemplate={vi.fn()} onFold={vi.fn()} favorites={[]} onFavorite={vi.fn()} />,
  );

  it("has four tabs, All and one for each group", () => {
    for (const name of ["All", "AI", "Tools", "Flow"]) expect(html).toContain(`>${name}</button>`);
  });

  it("shows each group under a heading that folds, all open at first", () => {
    for (const title of ["AI steps", "Tools &amp; connectors", "Flow control"]) expect(html).toContain(title);
    expect(html.match(/aria-expanded="true"/g)).toHaveLength(3);
  });

  it("offers templates in a card of their own, not as a tab", () => {
    expect(html).toContain("Browse templates");
    expect(html).not.toContain(">Templates</button>");
  });

  it("keeps the search and says what it is for", () => {
    expect(html).toContain('aria-label="Search steps"');
    expect(html).toContain("Search for a step");
  });
});
