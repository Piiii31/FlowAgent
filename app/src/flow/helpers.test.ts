import { describe, expect, it } from "vitest";
import { cardsFor, helperLine, helperState, helperWords } from "./helpers";

const helper = (id: string, ok: boolean | null = null) => ({ id, ok });
const ids = (cards: { id: string }[]) => cards.map((card) => card.id);

describe("helperState", () => {
  it("is working until it ends", () => {
    expect(helperState(helper("a"), true)).toBe("working");
    expect(helperState(helper("a", true), true)).toBe("done");
    expect(helperState(helper("a", false), true)).toBe("failed");
  });

  it("was stopped if the step ended before it did", () => {
    expect(helperState(helper("a"), false)).toBe("stopped");
  });
});

describe("cardsFor", () => {
  it("shows every helper when they fit", () => {
    expect(cardsFor([helper("a"), helper("b", true)])).toEqual({
      cards: [helper("a"), helper("b", true)],
      more: 0,
    });
  });

  it("keeps those at work in view, in the order they started", () => {
    const all = [helper("a", true), helper("b"), helper("c", true), helper("d"), helper("e")];
    const { cards, more } = cardsFor(all);
    expect(ids(cards)).toEqual(["b", "d", "e"]);
    expect(more).toBe(2);
  });

  it("fills what is left with the ones that ended last", () => {
    const all = [helper("a", true), helper("b", true), helper("c", false), helper("d")];
    const { cards, more } = cardsFor(all);
    expect(ids(cards)).toEqual(["b", "c", "d"]);
    expect(more).toBe(1);
  });
});

describe("helperWords", () => {
  it("counts them, and says when one failed", () => {
    expect(helperWords([helper("a", true)])).toBe("1 helper");
    expect(helperWords([helper("a", true), helper("b", true), helper("c", true)])).toBe("3 helpers");
    expect(helperWords([helper("a", true), helper("b", false)])).toBe("2 helpers, 1 failed");
  });
});

describe("helperLine", () => {
  it("says what it is doing while it works, and how it ended after", () => {
    expect(helperLine({ ok: null, doing: "Reading report.docx" }, true)).toBe("Reading report.docx");
    expect(helperLine({ ok: null, doing: "" }, true)).toBe("Starting");
    expect(helperLine({ ok: true, doing: "" }, true)).toBe("Done");
    expect(helperLine({ ok: false, doing: "" }, false)).toBe("Failed");
    expect(helperLine({ ok: null, doing: "Reading report.docx" }, false)).toBe("Stopped");
  });
});
