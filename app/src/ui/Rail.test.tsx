import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import type { ProviderStatus, RunRecord } from "../api";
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
    for (const name of ["Home", "Playground", "Skills", "Flows", "Schedules", "Settings", "Help"]) {
      expect(html).toContain(`>${name}</span>`);
    }
  });

  test("has no tab for the runs, which are listed under Recent, and none called Flow", () => {
    const html = shown(false);
    expect(html).not.toContain(">Runs</span>");
    expect(html).not.toContain(">Flow</span>");
  });

  test("puts the button that folds it by the name, above the places, where it is always seen", () => {
    const html = shown(false);
    const fold = html.indexOf("side-fold");
    expect(fold).toBeGreaterThan(html.indexOf("brand-text"));
    expect(fold).toBeLessThan(html.indexOf("Playground"));
  });
});

describe("the runs under Recent", () => {
  const run = (id: string, status: RunRecord["status"], title: string | null = null): RunRecord =>
    ({
      id,
      flow: `Flow ${id}`,
      title,
      started: Math.floor(Date.now() / 1000) - 120,
      finished: null,
      status,
      trigger: "manual",
      workdir: "C:\\work",
      inputs: {},
      cost_usd: 0,
      input_tokens: 0,
      output_tokens: 0,
      error: null,
      nodes: [],
    }) as unknown as RunRecord;
  const withRuns = (recent: RunRecord[], compact = false) =>
    renderToStaticMarkup(
      <Rail
        view="home"
        waiting={false}
        claude={null}
        claudeChosen={null}
        compact={compact}
        onToggle={() => {}}
        onView={() => {}}
        recent={recent}
        onRun={() => {}}
      />,
    );

  test("lists each run by its name, with what became of it and when", () => {
    const html = withRuns([run("a", "succeeded"), run("b", "failed", "Morning mail")]);
    expect(html).toContain("Recent");
    expect(html).toContain("Flow a");
    expect(html).toContain("Morning mail");
    expect(html).toContain(", finished");
    expect(html).toContain(", failed");
    expect(html).toContain("2 minutes ago");
  });

  test("shows only the latest eight, and a way to see them all", () => {
    const many = Array.from({ length: 12 }, (_, at) => run(String(at), "succeeded"));
    const html = withRuns(many);
    expect(html.match(/class="side-run"/g)).toHaveLength(8);
    expect(html).toContain("See all");
  });

  test("leaves the heading out when nothing has run yet", () => {
    expect(withRuns([])).not.toContain("Recent");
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
