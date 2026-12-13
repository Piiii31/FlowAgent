import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { FlowApp } from "../flow/appUse";
import { AppAllowDialog } from "./AppAllowDialog";

const crm: FlowApp = {
  connector: "crm",
  app: "crm-1",
  name: "My CRM",
  hasData: true,
  steps: ["read", "write"],
  changing: ["write"],
  allowed: false,
  reaches: [],
};

const shown = (apps: FlowApp[], then: "run" | "schedule" = "run") =>
  renderToStaticMarkup(
    <AppAllowDialog apps={apps} then={then} onAllow={() => {}} onCancel={() => {}} />,
  );

describe("the question before a flow touches your apps", () => {
  it("says which steps read and which may change", () => {
    const html = shown([crm]);
    expect(html).toContain("My CRM");
    expect(html).toContain("read reads its data");
    expect(html).toContain("write reads and may change its data");
  });

  it("warns when what it reads could leave this computer", () => {
    expect(shown([crm])).not.toContain("could be sent");
    const html = shown([{ ...crm, reaches: ["the web", "commands on this computer"] }]);
    expect(html).toContain("also reaches the web and commands on this computer");
    expect(html).toContain("could be sent there");
  });

  it("says what a yes starts", () => {
    expect(shown([crm])).toContain("Allow and run");
    expect(shown([crm], "schedule")).toContain("Allow and schedule");
  });
});
