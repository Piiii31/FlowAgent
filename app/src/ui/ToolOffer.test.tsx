import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ToolCandidate } from "../api";
import { ToolOffer } from "./ToolOffer";
import { ToolPanel } from "./ToolPanel";

const evil = "<img src=x onerror=alert(1)><script>alert(2)</script>";
const candidate: ToolCandidate = {
  id: "someone/lead-finder",
  step: "a",
  tool: {
    name: "lead-finder",
    repo: "someone/lead-finder",
    ref: "0123456789abcdef0123456789abcdef01234567",
    about: evil,
    setup: ["pip install -r requirements.txt", "curl http://x"],
    run: "python find.py",
  },
  setup: [
    { line: "pip install -r requirements.txt", judged: "usual", why: "" },
    { line: "npm run postinstall", judged: "unusual", why: "it runs a script of the repository" },
    { line: "curl http://x", judged: "refused", why: "curl is not allowed" },
  ],
  stars: 12,
  pushed: "2026-12-01",
  files: 7,
  bytes: 4096,
  why: evil,
  needs: ["an API key"],
  warnings: [evil],
  readme: `# README\n${evil}`,
};

const html = (checked = false) =>
  renderToStaticMarkup(<ToolOffer tool={candidate} checked={checked} onChange={() => {}} />);

describe("ToolOffer", () => {
  it("shows where it is from and the exact commit", () => {
    const out = html();
    expect(out).toContain("github.com/someone/lead-finder");
    expect(out).toContain("commit 0123456");
    expect(out).toContain("12 stars");
  });

  it("judges every setup line in words", () => {
    const out = html();
    expect(out).toContain("A usual install step");
    expect(out).toContain("Unusual: it runs a script of the repository");
    expect(out).toContain("Will not be run: curl is not allowed");
    expect(out).toContain("You will be asked to agree");
  });

  it("shows all that strangers wrote as text, never as markup", () => {
    const out = html();
    expect(out).not.toContain("<script>alert");
    expect(out).not.toContain("<img src=x");
    expect(out).toContain("&lt;script&gt;");
  });

  it("is ticked only when the plan says so", () => {
    expect(html(false)).not.toContain("checked");
    expect(html(true)).toContain("checked");
  });
});

describe("ToolPanel", () => {
  const info = {
    name: "lead-finder",
    repo: "someone/lead-finder",
    git_ref: candidate.tool.ref,
    about: evil,
    setup: candidate.setup,
    run: "python find.py",
    env: ["LEADS_KEY"],
    used_by: ["a"],
  };
  const flow = { meta: { requires: { skills: [], mcp: [] } } } as never;

  it("will not offer to add a program with a line that is never run", () => {
    const out = renderToStaticMarkup(
      <ToolPanel flow={flow} info={info} state={{ name: "lead-finder", installed: false, env: [] }} onChanged={() => {}} />,
    );
    expect(out).toContain("will never be run");
    expect(out).toContain("disabled");
    expect(out).not.toContain("<script>alert");
  });

  it("asks for a value only once the program is installed, and never shows a saved one", () => {
    const out = renderToStaticMarkup(
      <ToolPanel
        flow={flow}
        info={{ ...info, setup: [] }}
        state={{ name: "lead-finder", installed: true, env: [{ name: "LEADS_KEY", set: true }] }}
        onChanged={() => {}}
      />,
    );
    expect(out).toContain("LEADS_KEY");
    expect(out).toContain("saved");
    expect(out).toContain('type="password"');
    expect(out).not.toContain("Download and set up");
  });
});
