import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import { NeedsStrip } from "./NeedsStrip";

const needs = [
  { service: "Gmail", search: "gmail", steps: ["read_mail", "reply"] },
  { service: "Slack", search: "slack", steps: ["post"] },
];

const draw = (list = needs) => renderToStaticMarkup(<NeedsStrip needs={list} onFind={vi.fn()} onDismiss={vi.fn()} />);

describe("what an imported flow still needs", () => {
  test("says in plain words what is missing", () => {
    const html = draw();
    expect(html).toContain("Used in n8n, needs a connector");
  });

  test("has a button for each service, saying how many steps it is for", () => {
    const html = draw();
    expect(html).toContain('aria-label="Find a connector for Gmail (2 steps)"');
    expect(html).toContain('aria-label="Find a connector for Slack (1 step)"');
    expect(html).toContain("Gmail");
    expect(html).toContain("Slack");
  });

  test("can be put away, and is not drawn when nothing is missing", () => {
    expect(draw()).toContain('aria-label="Not now"');
    expect(draw([])).toBe("");
  });
});
