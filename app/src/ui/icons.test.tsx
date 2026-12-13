import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import * as icons from "./icons";
import { Bell, HouseDuo, PanelLeftClose, PanelRightClose, Plus, Star } from "./icons";

const drawn = renderToStaticMarkup;

describe("the app's pictures", () => {
  test("are hidden from screen readers unless they are given a name", () => {
    expect(drawn(<Bell />)).toContain('aria-hidden="true"');
    const named = drawn(<Bell aria-label="Notifications" />);
    expect(named).not.toContain("aria-hidden");
    expect(named).toContain('role="img"');
  });

  test("take a size and keep a class", () => {
    const html = drawn(<Bell size={13} className="toast-icon" />);
    expect(html).toContain('width="13"');
    expect(html).toContain('height="13"');
    expect(html).toContain('class="toast-icon"');
  });

  test("can be drawn bolder", () => {
    expect(drawn(<Plus />).match(/stroke-width="[^"]*"/g)).toEqual(['stroke-width="1.5"']);
    expect(drawn(<Plus strokeWidth={3} />).match(/stroke-width="[^"]*"/g)).toEqual(['stroke-width="3"']);
  });

  test("leave their inside to the page, so a chosen star can be filled", () => {
    // Only the picture itself says "no fill": a style on it then reaches the drawing.
    expect(drawn(<Star />).match(/fill="none"/g)).toHaveLength(1);
  });

  test("show which side a panel is on", () => {
    // Solar draws the divider on the right (x = 15), so the left panel is the mirrored one.
    expect(drawn(<PanelRightClose />)).not.toContain("matrix");
    expect(drawn(<PanelLeftClose />)).toContain("matrix(-1 0 0 1 24 0)");
  });

  test("have two tones for the side bar and the steps", () => {
    expect(drawn(<HouseDuo />)).toContain('opacity=".5"');
  });

  test("all draw something, and load nothing from elsewhere", () => {
    const all = Object.entries(icons);
    expect(all.length).toBeGreaterThan(110);
    for (const [name, Picture] of all) {
      const html = drawn(<Picture />);
      expect(html, name).toMatch(/<(path|circle|rect|ellipse)/);
      expect(html, name).not.toMatch(/href|url\(|<script|<image/);
    }
  });
});
