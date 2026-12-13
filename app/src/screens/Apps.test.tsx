import type { ComponentProps } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AppInfo } from "../api";
import { Apps } from "./Apps";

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

const nothing = () => {};
const drawn = (apps: AppInfo[] | null, pinned: string[] = [], more: Partial<ComponentProps<typeof Apps>> = {}) =>
  renderToStaticMarkup(
    <Apps
      apps={apps}
      pinned={pinned}
      job={null}
      folder="C:/work"
      defaultModel="sonnet"
      onOpen={nothing}
      onPin={nothing}
      onDelete={nothing}
      onBuild={nothing}
      onStop={nothing}
      onDismiss={nothing}
      onBack={nothing}
      onAddFile={nothing}
      onShare={nothing}
      onAllowSites={nothing}
      onBlockSites={nothing}
      running={null}
      onChooseFlow={nothing}
      onRemoveFlow={nothing}
      onStopRun={nothing}
      {...more}
    />,
  );

describe("the Apps screen", () => {
  it("says what an app is when there are none", () => {
    const html = drawn([]);
    expect(html).toContain("No apps yet");
    expect(html).toContain("cannot reach FlowAgent or your files");
  });

  it("says nothing before the list is read", () => {
    expect(drawn(null)).not.toContain("No apps yet");
  });

  it("lists each app with what it does, and a way to open it", () => {
    const html = drawn([crm]);
    expect(html).toContain("Customers");
    expect(html).toContain("Who to call next.");
    expect(html).toContain('aria-label="Open Customers"');
    expect(html).toContain('aria-label="Delete Customers"');
  });

  it("shows which apps are in the side bar", () => {
    expect(drawn([crm])).toContain('aria-pressed="false"');
    expect(drawn([crm], ["crm"])).toContain('aria-pressed="true"');
  });
});

describe("an app that asks for the internet", () => {
  const weather = { ...crm, name: "Weather", sites: ["api.example.com"] };

  it("says it is offline, and offers to allow it", () => {
    const html = drawn([weather]);
    expect(html).toContain("Offline. It asks to reach api.example.com.");
    expect(html).toContain('aria-label="Allow internet for Weather"');
    expect(html).not.toContain("Turn internet off");
  });

  it("says what it may reach, and offers to stop it", () => {
    const html = drawn([{ ...weather, allowedSites: ["api.example.com"] }]);
    expect(html).toContain("Can reach api.example.com.");
    expect(html).toContain('aria-label="Turn internet off for Weather"');
    expect(html).not.toContain("Allow internet");
  });

  it("is not spoken of for an app that does not ask", () => {
    expect(drawn([crm])).not.toContain("internet");
  });
});

describe("building an app from the Apps screen", () => {
  const working = { id: "crm", name: "Customers", change: true, lines: ["Claude is building the app", "Writing app.js"] };

  it("offers to build one, and to change one there is", () => {
    const html = drawn([crm]);
    expect(html).toContain("Build an app");
    expect(html).toContain('aria-label="Change Customers"');
  });

  it("shows what Claude is doing, with a way to stop", () => {
    const html = drawn([crm], [], { job: working });
    expect(html).toContain("Changing Customers");
    expect(html).toContain("Writing app.js");
    expect(html).toContain(">Stop<");
  });

  it("starts one build at a time", () => {
    const html = drawn([crm], [], { job: working });
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*aria-label="Change Customers"|aria-label="Change Customers"[^>]*disabled=""/);
  });

  it("says why an app was not built, until told to close it", () => {
    const failed = { id: null, name: "", change: false, lines: [], failed: "the app still did not work after two fixes" };
    const html = drawn([], [], { job: failed });
    expect(html).toContain('role="alert"');
    expect(html).toContain("The app still did not work after two fixes");
    expect(html).toContain(">Close<");
    expect(html).not.toContain(">Stop<");
  });

  it("offers the version before only when there is one", () => {
    expect(drawn([crm])).not.toContain("Go back");
    expect(drawn([{ ...crm, version: 2, previous: 1 }])).toContain("Go back to version 1");
  });
});

describe("sharing from the Apps screen", () => {
  it("offers to add an app someone sent, also while there is none", () => {
    for (const apps of [[], [crm]]) expect(drawn(apps)).toContain("Add from a file");
    expect(drawn([])).toContain("add one someone sent you");
  });

  it("offers to share each app", () => {
    expect(drawn([crm])).toContain('aria-label="Share Customers"');
  });

  it("marks an app from someone else", () => {
    expect(drawn([{ ...crm, received: true }])).toContain("from someone else");
    expect(drawn([crm])).not.toContain("from someone else");
  });
});

describe("an app with buttons that run a flow", () => {
  const button = { name: "Write follow-up", about: "Drafts a message.", flow: null, flowName: null };
  const app = { ...crm, buttons: [button] };
  const picked = { ...app, buttons: [{ ...button, flow: "D:/f.md", flowName: "Follow up" }] };

  it("lists each button and offers to pick its flow", () => {
    const html = drawn([app]);
    expect(html).toContain("Buttons that run a flow");
    expect(html).toContain("Write follow-up");
    expect(html).toContain("Drafts a message.");
    expect(html).toContain("No flow picked");
    expect(html).toContain('aria-label="Choose flow for Write follow-up in Customers"');
    expect(html).not.toContain("Remove flow");
  });

  it("names the flow that was picked, to change or remove", () => {
    const html = drawn([picked]);
    expect(html).toContain("Runs Follow up");
    expect(html).toContain('aria-label="Change flow for Write follow-up in Customers"');
    expect(html).toContain('aria-label="Remove flow for Write follow-up in Customers"');
  });

  it("offers to stop the one that is running", () => {
    const html = drawn([picked], [], { running: { app: "crm", button: "Write follow-up" } });
    expect(html).toContain("Running now");
    expect(html).toContain('aria-label="Stop Write follow-up in Customers"');
    expect(drawn([picked])).not.toContain("Running now");
  });

  it("shows nothing about buttons for an app without them", () => {
    expect(drawn([crm])).not.toContain("Buttons that run a flow");
  });
});
