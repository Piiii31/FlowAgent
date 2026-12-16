import { describe, expect, test } from "vitest";
import { serverSummary, terminalCommand } from "./developer";
import { emptyFlow } from "./graph";

describe("serverSummary", () => {
  test("a program is shown as the command it runs", () => {
    const config = { command: "npx", args: ["-y", "server-github"] };
    expect(serverSummary(config)).toEqual({ does: "Runs npx -y server-github", env: [] });
  });

  test("a service is shown as the address it calls", () => {
    expect(serverSummary({ type: "http", url: "https://example.com/mcp" }).does).toBe(
      "Sends to https://example.com/mcp",
    );
  });

  test("it lists what is read from the environment, once each", () => {
    const config = {
      command: "x",
      args: ["--key", "${API_KEY}"],
      env: { TOKEN: "${GITHUB_TOKEN:-none}", AGAIN: "${API_KEY}" },
    };
    expect(serverSummary(config).env).toEqual(["API_KEY", "GITHUB_TOKEN"]);
  });

  test("one of the removed apps is said to be one", () => {
    expect(serverSummary({ app: "crm" })).toEqual({
      does: "One of the apps that FlowAgent used to have. Apps were removed in 0.2.",
      env: [],
    });
  });

  test("an empty or odd entry says it is not set up", () => {
    for (const config of [{ command: "", args: [] }, null, "text", {}]) {
      expect(serverSummary(config).does).toBe("Not set up yet");
    }
  });
});

describe("terminalCommand", () => {
  const flow = emptyFlow(1);

  test("gives no line for a flow that names a removed app, which would not run", () => {
    const uses = {
      ...flow,
      meta: {
        ...flow.meta,
        requires: { skills: [], mcp: [{ name: "crm", config: { app: "crm" } }] },
      },
    };
    expect(terminalCommand("a.md", "", uses)).toBeNull();
  });

  test("quotes the file and the folder", () => {
    expect(terminalCommand("C:\\my flows\\a.md", "D:\\work", flow)).toBe(
      'flowagent run "C:\\my flows\\a.md" --workdir "D:\\work"',
    );
  });

  test("names every question the flow asks", () => {
    const asking = {
      ...flow,
      meta: {
        ...flow.meta,
        inputs: {
          topic: { type: "text" as const, required: true },
          tone: { type: "text" as const, required: false, default: "dry" },
        },
      },
    };
    expect(terminalCommand("a.md", "", asking)).toBe(
      'flowagent run "a.md" --input topic="..."',
    );
  });

  test("an unsaved flow has no command yet", () => {
    expect(terminalCommand(null, "D:\\work", flow)).toBeNull();
  });
});
