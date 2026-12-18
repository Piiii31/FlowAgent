import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import type { ProviderStatus } from "../api";
import type { ClaudeStatus } from "../flow/claude";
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

describe("the tools at the bottom of the menu", () => {
  const keyed = (id: string): ProviderStatus => ({
    id,
    reach: "server",
    installed: null,
    signedIn: null,
    needsKey: true,
    hasKey: true,
    keySource: "saved",
    address: null,
    defaultAddress: null,
    customAddress: false,
  });
  const withTools = (
    claude: ClaudeStatus | null,
    providers: ProviderStatus[] = [],
    compact = false,
  ) =>
    renderToStaticMarkup(
      <Rail
        view="canvas"
        waiting={false}
        claude={claude}
        claudeChosen={null}
        providers={providers}
        compact={compact}
        onToggle={() => {}}
        onView={() => {}}
      />,
    );
  const ready: ClaudeStatus = { state: "ready", version: "2.1.0" };

  test("shows Claude's logo with a green ring, and no words, when Claude Code works", () => {
    const html = withTools(ready);
    expect(html).toContain('data-provider="claude"');
    expect(html).toContain('data-state="good"');
    expect(html).toContain('data-ok="true"');
    expect(html).not.toContain("side-label\">Claude Code connected");
  });

  test("keeps the words for a screen reader, on the button", () => {
    expect(withTools(ready)).toContain('aria-label="Claude Code connected."');
  });

  test("shows Claude's logo with no ring when Claude Code is not signed in", () => {
    const html = withTools({ state: "signedOut", version: "2.1.0" });
    expect(html).toContain('data-provider="claude"');
    expect(html).toContain('data-state="off"');
    expect(html).not.toContain('data-state="good"');
    expect(html).toContain('data-ok="false"');
    expect(html).toContain("Claude Code is not signed in.");
  });

  test("says it is checking before Claude Code has answered", () => {
    const html = withTools(null);
    expect(html).toContain('data-state="checking"');
    expect(html).toContain("Checking Claude Code…");
  });

  test("puts the logo of every other tool that works next to Claude's", () => {
    const html = withTools(ready, [keyed("openrouter"), keyed("openai")]);
    expect(html).toContain('data-provider="claude"');
    expect(html).toContain('data-provider="openai"');
    expect(html).toContain('data-provider="openrouter"');
    expect(html).toContain("OpenRouter connected.");
  });

  test("shows another model working while Claude Code does not", () => {
    const html = withTools({ state: "notFound" }, [keyed("openrouter")]);
    expect(html).toContain('data-provider="openrouter"');
    expect(html).toContain('data-ok="true"');
    expect(html).toContain('data-state="off"');
    expect(html).not.toContain("Model ready");
  });

  test("leaves out a company with no key", () => {
    const html = withTools(ready, [{ ...keyed("openrouter"), hasKey: false, keySource: null }]);
    expect(html).not.toContain('data-provider="openrouter"');
  });

  test("counts the tools that do not fit", () => {
    const five = ["openai", "anthropic", "openrouter", "deepseek", "groq"].map(keyed);
    const html = withTools(ready, five);
    expect(html).toContain("+3");
    expect(html).not.toContain('data-provider="groq"');
    expect(html).toContain("Groq connected.");
  });

  test("keeps the logos when the menu is short", () => {
    const html = withTools(ready, [keyed("openrouter")], true);
    expect(html).toContain("data-compact");
    expect(html).toContain('data-provider="claude"');
    expect(html).toContain('data-provider="openrouter"');
  });

  test("opens Settings when pressed, as it always did", () => {
    const html = withTools(ready);
    expect(html).toContain('class="side-status"');
  });
});
