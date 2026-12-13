import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Press } from "../api";
import type { PressState } from "../flow/press";
import { PressDialog } from "./PressDialog";

const press: Press = {
  appName: "Customers",
  flowName: "Follow up",
  budgetUsd: 1,
  givenLimit: true,
  sends: "Ada, last order in May",
  reaches: [],
  apps: [],
  permissions: [],
  auto: [],
  browser: [],
};

const asking: PressState = {
  app: "crm",
  ask: 41,
  button: "Write follow-up",
  text: "Ada, last order in May",
  stage: "asking",
  press,
  problem: null,
  run: null,
  hidden: false,
};

const shown = (state: PressState) =>
  renderToStaticMarkup(
    <PressDialog
      state={state}
      folder="D:/work"
      onRun={() => {}}
      onCancel={() => {}}
      onStop={() => {}}
      onHide={() => {}}
      onClose={() => {}}
      onPick={() => {}}
    />,
  );

describe("the question a button in an app leads to", () => {
  it("says which flow, what it may spend, where it works and what it is told", () => {
    const html = shown(asking);

    expect(html).toContain("Run a flow for Customers?");
    expect(html).toContain("Follow up");
    expect(html).toContain("Write follow-up");
    expect(html).toContain("$1.00");
    expect(html).toContain("no limit of its own");
    expect(html).toContain("D:/work");
    expect(html).toContain("Ada, last order in May");
    expect(html).toContain(">Cancel<");
    expect(html).toContain(">Run<");
  });

  it("shows what the app sends as words, never as a page", () => {
    const html = shown({ ...asking, press: { ...press, sends: "<img src=x onerror=alert(1)>" } });

    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;img");
  });

  it("says when nothing is sent, and when the flow has its own limit", () => {
    const html = shown({ ...asking, press: { ...press, sends: null, givenLimit: false } });

    expect(html).toContain("The app sends the flow nothing.");
    expect(html).not.toContain("no limit of its own");
  });

  it("warns about where the flow reaches and which apps it uses", () => {
    const html = shown({
      ...asking,
      press: {
        ...press,
        reaches: ["the web", "your browser"],
        apps: [
          {
            connector: "customers",
            app: "crm",
            name: "Customers",
            hasData: true,
            steps: ["look"],
            changing: ["look"],
            allowed: false,
            reaches: ["the web", "your browser"],
          },
        ],
      },
    });

    expect(html).toContain("the web and your browser");
    expect(html).toContain("It may change what Customers keeps.");
  });

  it("says what the steps may do, never less than is allowed", () => {
    expect(shown(asking)).toContain("Steps use no tools: they only read and write text.");

    const html = shown({ ...asking, press: { ...press, permissions: ["Read", "Write", "Bash"] } });

    expect(html).toContain("Steps may read files, change files and run commands.");
  });

  it("needs a tick of its own before a flow with auto or browser steps runs", () => {
    const html = shown({ ...asking, press: { ...press, auto: ["free"], browser: ["web"] } });

    expect(html).toContain("Auto mode (free)");
    expect(html).toContain("Your browser (web)");
    expect(html).toContain("I have read this and want it to run");
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*>Run</);
    // Without them there is nothing to tick.
    expect(shown(asking)).not.toContain("I have read this");
    expect(shown(asking)).not.toMatch(/disabled=""[^>]*>Run</);
  });

  it("offers to stop or put away a flow that is running", () => {
    const html = shown({ ...asking, stage: "running", run: "run-1" });

    expect(html).toContain("Running Follow up");
    expect(html).toContain(">Stop<");
    expect(html).toContain(">Hide<");
    expect(html).not.toContain(">Run<");
  });

  it("says that the app is closed while its flow still runs", () => {
    const html = shown({ ...asking, stage: "running", run: "run-1", closed: true });

    expect(html).toContain("Customers was closed. The answer is kept under Runs.");
    expect(html).not.toContain("goes back to");
    expect(html.match(/under Runs/g)).toHaveLength(1);
  });

  it("says what went wrong and offers to pick a flow", () => {
    const html = shown({ ...asking, stage: "failed", press: null, problem: "No flow is picked." });

    expect(html).toContain('role="alert"');
    expect(html).toContain("No flow is picked.");
    expect(html).toContain(">Pick a flow<");
    expect(html).toContain(">Close<");
  });
});
