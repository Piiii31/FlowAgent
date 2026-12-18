import { renderToStaticMarkup } from "react-dom/server";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { Home } from "../screens/Home";
import type { Check } from "../flow/health";
import { DEFAULTS } from "../flow/settings";
import { CheckLine } from "./SetupCheck";

const evil = "<img src=x onerror=alert(1)>";

describe("a line of the setup check", () => {
  const line = (over: Partial<Check>): Check => ({ id: "x", tone: "ok", title: "Claude Code is ready", about: "Version 2.1.0.", ...over });

  it("says how it stands in words, so colour is not the only sign", () => {
    expect(renderToStaticMarkup(<CheckLine check={line({ tone: "ok" })} onFix={() => {}} />)).toContain("Ready. ");
    expect(renderToStaticMarkup(<CheckLine check={line({ tone: "problem" })} onFix={() => {}} />)).toContain("Needs you. ");
    expect(renderToStaticMarkup(<CheckLine check={line({ tone: "quiet" })} onFix={() => {}} />)).toContain("Optional. ");
  });

  it("has a button only when there is something to do", () => {
    const none = renderToStaticMarkup(<CheckLine check={line({})} onFix={() => {}} />);
    expect(none).not.toContain("<button");
    const some = renderToStaticMarkup(
      <CheckLine check={line({ tone: "problem", fix: { kind: "settings", label: "Open Settings" } })} onFix={() => {}} />,
    );
    expect(some).toContain(">Open Settings</button>");
  });

  it("shows the name of a connector as text, never as a page", () => {
    const html = renderToStaticMarkup(<CheckLine check={line({ title: `${evil} needs a key` })} onFix={() => {}} />);
    expect(html).toContain("&lt;img src=x");
    expect(html).not.toContain("<img");
  });
});

describe("Home", () => {
  // There is no page here: Home asks the browser for a saved choice and for the launch screen.
  beforeAll(() => {
    vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
    vi.stubGlobal("document", { getElementById: () => null });
  });
  afterAll(() => vi.unstubAllGlobals());

  const page = () =>
    renderToStaticMarkup(
    <Home
      claude={{ state: "ready", version: "2.1.0" }}
      claudeProblem={null}
      folder="C:\\Users\\me\\FlowAgent"
      folderChosen={true}
      onPickFolder={() => {}}
      githubReady={true}
      onConnectGithub={() => {}}
      favorites={[]}
      onFavorite={() => {}}
      onRemoveFavorite={() => {}}
      onOpenFile={() => {}}
      onExample={() => {}}
      onCreate={() => {}}
      onCheck={() => {}}
      onStartEmpty={() => {}}
      onRuns={() => {}}
      onSettings={() => {}}
      onClaude={() => {}}
      settings={DEFAULTS}
      onChangeSettings={() => {}}
      onProviders={() => {}}
    />,
  );

  it("has a box to say what the flow should do, with a name for the screen reader", () => {
    expect(page()).toContain('aria-label="Describe a flow"');
    expect(page()).toContain(">What should it do?</label>");
  });

  it("cannot be sent empty", () => {
    expect(page()).toMatch(/<button type="submit"[^>]*disabled=""[^>]*>/);
  });

  it("has a way to check the setup", () => {
    expect(page()).toContain("Check my setup");
  });
});
