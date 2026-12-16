import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { Rail } from "./Rail";

const shown = (compact: boolean) =>
  renderToStaticMarkup(
    <Rail
      view="canvas"
      waiting={false}
      claude={null}
      claudeChosen={null}
      compact={compact}
      onToggle={() => {}}
      onView={() => {}}
    />,
  );

describe("the menu at the side", () => {
  test("offers to fold itself while the words show", () => {
    const html = shown(false);
    expect(html).toContain("Fold the menu");
    expect(html).toContain('aria-expanded="true"');
    expect(html).not.toContain("data-compact");
  });

  test("offers to open again while only the pictures show", () => {
    const html = shown(true);
    expect(html).toContain("Open the menu");
    expect(html).toContain('aria-expanded="false"');
    expect(html).toContain("data-compact");
  });

  test("still names every place for a screen reader when short", () => {
    const html = shown(true);
    for (const name of ["Home", "Flow", "Skills", "Runs", "Schedules", "Settings", "Help"]) {
      expect(html).toContain(`>${name}</span>`);
    }
  });
});
