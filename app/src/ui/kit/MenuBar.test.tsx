import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { MenuBar, type BarMenu } from "./MenuBar";

const menus: BarMenu[] = [
  { name: "File", entries: [{ label: "New flow", run: () => {} }, null, { label: "Save", run: () => {} }] },
  { name: "Edit", entries: [{ label: "Undo", keys: "Ctrl+Z", run: () => {} }] },
  { name: "View", entries: [] },
];

describe("the menu bar", () => {
  test("names each menu, in order, as buttons in one labelled bar", () => {
    const html = renderToStaticMarkup(<MenuBar menus={menus} />);
    expect(html).toContain('aria-label="Menus"');
    const at = ["File", "Edit", "View"].map((name) => html.indexOf(`>${name}</button>`));
    expect(at.every((place) => place > 0)).toBe(true);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });

  test("keeps what is in a menu out of the page until the menu is opened", () => {
    const html = renderToStaticMarkup(<MenuBar menus={menus} />);
    expect(html).not.toContain("New flow");
  });
});
