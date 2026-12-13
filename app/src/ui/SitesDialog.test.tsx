import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AppInfo } from "../api";
import { SitesDialog } from "./SitesDialog";

const weather: AppInfo = {
  id: "weather",
  name: "Weather",
  description: "Today's sky.",
  version: 1,
  sites: ["api.example.com", "maps.example.org"],
  allowedSites: [],
  buttons: [],
  hasData: true,
  changed: 0,
  previous: null,
  received: false,
};

const shown = (app: AppInfo, opening = false) =>
  renderToStaticMarkup(
    <SitesDialog app={app} opening={opening} onAllow={() => {}} onOffline={() => {}} onCancel={() => {}} />,
  );

describe("the question before an app reaches the internet", () => {
  it("names the sites and says what can go there", () => {
    const html = shown(weather);
    expect(html).toContain("Let Weather reach the internet?");
    expect(html).toContain("api.example.com");
    expect(html).toContain("maps.example.org");
    expect(html).toContain("What you type in it, and what it keeps, can be sent there.");
    expect(html).not.toContain("Someone else made");
    expect(shown({ ...weather, received: true })).toContain("Someone else made this app.");
  });

  it("names only the sites still waiting", () => {
    expect(shown({ ...weather, allowedSites: ["api.example.com"] })).not.toContain("api.example.com");
  });

  it("offers to open it offline only when it was being opened", () => {
    expect(shown(weather)).not.toContain("Open offline");
    expect(shown(weather)).toContain(">Allow<");
    expect(shown(weather, true)).toContain("Open offline");
    expect(shown(weather, true)).toContain("Allow and open");
  });
});
