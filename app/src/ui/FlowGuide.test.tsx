import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GUIDE_KEYS, GUIDE_STEPS } from "../flow/guide";
import { SHORTCUTS } from "../flow/shortcuts";
import { FlowGuide } from "./FlowGuide";
import { Header } from "./Header";

const guide = () => renderToStaticMarkup(<FlowGuide onClose={() => {}} onFullHelp={() => {}} />);

describe("the guide for the Flow tab", () => {
  it("is a dialog named after the question a new person has", () => {
    expect(guide()).toContain('aria-label="How this screen works"');
  });

  it("walks through add, join, set up, ask and run, in that order", () => {
    const html = guide();
    const titles = GUIDE_STEPS.map((step) => step.title);
    expect(titles).toEqual(["Add a step", "Join the steps", "Set up a step", "Ask the AI", "Run it"]);
    const at = titles.map((title) => html.indexOf(title));
    expect(at.every((place) => place >= 0)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
  });

  it("numbers the steps, and says what to press in plain words", () => {
    const html = guide();
    expect(html).toContain("<ol");
    for (const step of GUIDE_STEPS) {
      expect(html).toContain(step.say);
      expect(step.say.length).toBeGreaterThan(20);
    }
  });

  it("lists the keys that work on the canvas, the same ones the Help lists", () => {
    const html = guide();
    expect(GUIDE_KEYS.length).toBeGreaterThanOrEqual(5);
    for (const name of GUIDE_KEYS) {
      const known = SHORTCUTS.find((each) => each.name === name);
      expect(known, `${name} is a shortcut`).toBeDefined();
      expect(html).toContain(known!.does);
      for (const key of known!.keys) expect(html).toContain(`<kbd>${key}</kbd>`);
    }
  });

  it("leads on to the full Help and can be closed", () => {
    const html = guide();
    expect(html).toContain("Open the full Help");
    // The keys wait behind a line, so the guide fits a small window and has something to focus.
    expect(html).toMatch(/<details[^>]*><summary>Keys that save time<\/summary>/);
    expect(html).toContain("Got it");
    // The keys start on the button that closes it, not on the line that folds the key list.
    expect(html).toMatch(/data-autofocus="[^"]*"[^>]*>Got it/);
  });

  it("keeps markup in plain text", () => {
    expect(guide()).not.toContain("<script");
  });
});

describe("the question mark in the header", () => {
  const header = (extra: object) =>
    renderToStaticMarkup(
      <Header
        name="Flow"
        onRename={() => {}}
        dirty={false}
        path={null}
        savedAt={null}
        folder="C:\\work"
        onPickFolder={() => {}}
        dark={false}
        onToggleTheme={() => {}}
        file={[]}
        share={[]}
        canShare
        canRun
        onRun={() => {}}
        hint={false}
        starred={false}
        onStar={() => {}}
        onHelp={() => {}}
        {...extra}
      />,
    );

  it("is a button with a name, beside the theme switch", () => {
    const html = header({});
    expect(html).toContain('aria-label="How this screen works"');
    expect(html.indexOf("How this screen works")).toBeLessThan(html.indexOf("Use the dark theme"));
  });
});
