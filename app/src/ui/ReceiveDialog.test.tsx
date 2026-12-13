import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Offer } from "../api";
import { ReceiveDialog } from "./ReceiveDialog";

const offer: Offer = {
  token: "t",
  name: "Customers",
  description: "Who to call next.",
  version: 1,
  files: ["app.js", "index.html"],
  sites: [],
  hasData: false,
  bytes: 2048,
  relation: "new",
  canCombine: false,
  yours: null,
  added: [],
  removed: [],
  changed: [],
};

const drawn = (over: Partial<Offer>, busy = false, changing = false) =>
  renderToStaticMarkup(
    <ReceiveDialog
      offer={{ ...offer, ...over }}
      busy={busy}
      changing={changing}
      onTake={() => {}}
      onCombine={() => {}}
      onClose={() => {}}
    />,
  );
const theirs = { relation: "diverged" as const, canCombine: true, yours: { id: "c", name: "Mine", version: 2 } };

describe("the dialog that shows an app from a file", () => {
  it("says what it is before it is added", () => {
    const html = drawn({});
    expect(html).toContain("Add Customers?");
    expect(html).toContain("Who to call next.");
    expect(html).toContain("2 files, 2 KB");
    expect(html).toContain(">Cancel</button>");
    expect(html).toMatch(/btn-primary[^>]*>Add it<\/button>/);
  });

  it("puts Claude first when both changed it", () => {
    const html = drawn(theirs);
    expect(html).toContain(">Keep mine</button>");
    expect(html).toContain(">Take theirs</button>");
    expect(html).toMatch(/btn-primary[^>]*>Combine with Claude<\/button>/);
  });

  it("does not start Claude while it is building something else", () => {
    expect(drawn(theirs, true)).toMatch(/<button[^>]*disabled=""[^>]*>Combine with Claude</);
    expect(drawn(theirs, true)).not.toMatch(/<button[^>]*disabled=""[^>]*>Take theirs</);
  });

  it("does not replace the app Claude is changing right now", () => {
    const html = drawn(theirs, true, true);
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*>Take theirs</);
    expect(html).toContain("Claude is changing it right now. Wait until that is done.");
  });
});
