import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AppInfo } from "../api";
import { BuildDialog } from "./BuildDialog";

const crm: AppInfo = {
  id: "crm",
  name: "Customers",
  description: "Who to call next.",
  version: 1,
  sites: [],
  allowedSites: [],
  buttons: [],
  hasData: true,
  changed: 0,
  previous: null,
  received: false,
};

const drawn = (app: AppInfo | null, combine?: string) =>
  renderToStaticMarkup(
    <BuildDialog
      app={app}
      combine={combine}
      folder="C:/work"
      defaultModel="sonnet"
      onCancel={() => {}}
      onBuild={() => {}}
    />,
  );

describe("the dialog that asks for an app", () => {
  it("asks what a new app should do, with a spending limit", () => {
    const html = drawn(null);
    expect(html).toContain("Build an app");
    expect(html).toContain('aria-label="What should the app do?"');
    expect(html).toContain("Spending limit");
    expect(html).toContain('value="2"');
    // Nothing to build yet.
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*>Build it</);
  });

  it("asks what to change in an app there is, and says its data stays", () => {
    const html = drawn(crm);
    expect(html).toContain("Change Customers");
    expect(html).toContain('aria-label="What should change?"');
    expect(html).toContain("What you saved in it stays");
    expect(html).toContain(">Change it<");
  });

  it("is ready to combine someone's version with yours", () => {
    const html = drawn(crm, "0123");
    expect(html).toContain("Combine into Customers");
    expect(html).toContain(">Put both sets of changes together.</textarea>");
    expect(html).toMatch(/<button[^>]*>Combine<\/button>/);
    expect(html).not.toMatch(/<button[^>]*disabled=""[^>]*>Combine</);
  });
});
