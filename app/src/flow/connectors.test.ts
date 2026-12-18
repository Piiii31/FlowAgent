import { describe, expect, it } from "vitest";
import { addConnector, brandOf, freeName, knownFirst, nameFor, READY, testResult } from "./connectors";
import { serverSummary } from "./developer";
import { emptyFlow } from "./graph";

describe("freeName", () => {
  it("keeps a name nothing has", () => {
    expect(freeName("github", ["linear"])).toBe("github");
  });

  it("numbers a name that is taken", () => {
    expect(freeName("github", ["github", "github-2"])).toBe("github-3");
  });

  it("stays clear of the names Claude Code keeps to itself", () => {
    expect(freeName("workspace", [])).toBe("workspace-2");
    expect(freeName("claude-in-chrome", [])).toBe("claude-in-chrome-2");
  });
});

describe("nameFor", () => {
  const servers = [{ name: "github", config: { url: "https://a" } }];

  it("is the name the flow already has for the same settings", () => {
    expect(nameFor(servers, "other", { url: "https://a" })).toBe("github");
  });

  it("is a free one for new settings", () => {
    expect(nameFor(servers, "github", { url: "https://b" })).toBe("github-2");
  });
});

describe("addConnector", () => {
  const flow = emptyFlow();
  const config = { command: "npx", args: ["-y", "thing"] };

  it("puts the connector in the flow under a free name", () => {
    const first = addConnector(flow, "thing", config);
    expect(first.name).toBe("thing");
    expect(first.flow.meta.requires.mcp).toEqual([{ name: "thing", config }]);

    const other = addConnector(first.flow, "thing", { command: "npx", args: ["else"] });
    expect(other.name).toBe("thing-2");
    expect(other.flow.meta.requires.mcp).toHaveLength(2);
  });

  it("uses the one already there for the same settings, however they are ordered", () => {
    const first = addConnector(flow, "thing", config);
    const again = addConnector(first.flow, "new-name", { args: ["-y", "thing"], command: "npx" });
    expect(again.name).toBe("thing");
    expect(again.flow).toBe(first.flow);
  });
});

describe("the ready-made connectors", () => {
  it("name only the keys they ask for, and hold no key themselves", () => {
    const keys = Object.fromEntries(READY.map((r) => [r.id, serverSummary(r.config).env]));
    expect(keys).toEqual({
      context7: [],
      playwright: [],
      github: ["GITHUB_PAT"],
      linear: ["LINEAR_API_KEY"],
      stripe: ["STRIPE_AGENT_KEY"],
      sentry: ["SENTRY_AUTH_TOKEN"],
    });
  });

  it("send a key only to its maker, and say where to get it", () => {
    const keyed = READY.filter((r) => serverSummary(r.config).env.length > 0);
    expect(keyed.map((r) => (r.config as { url: string }).url)).toEqual([
      "https://api.githubcopilot.com/mcp/",
      "https://mcp.linear.app/mcp",
      "https://mcp.stripe.com",
      "https://mcp.sentry.dev/mcp",
    ]);
    expect(keyed.every((r) => r.keyHint)).toBe(true);
  });
});

describe("testResult", () => {
  it("says what a status means", () => {
    expect(testResult("connected")).toEqual({ ok: true, text: "It answers." });
    expect(testResult("needs-auth").ok).toBe(false);
    expect(testResult("needs-auth").text).toContain("sign in");
    expect(testResult("failed").text).toContain("did not start");
    expect(testResult("pending").text).toContain("pending");
  });
});

describe("brandOf", () => {
  const at = (url: string) => brandOf({ type: "http", url });
  const run = (command: string, ...args: string[]) => brandOf({ command, args });

  it("knows a connector by the company's own address", () => {
    expect(at("https://api.githubcopilot.com/mcp/")).toBe("github");
    expect(at("https://mcp.notion.com/mcp")).toBe("notion");
    expect(at("https://mcp.linear.app/sse")).toBe("linear");
    expect(at("https://gmailmcp.googleapis.com/mcp/v1")).toBe("gmail");
    expect(at("https://drivemcp.googleapis.com/mcp/v1")).toBe("drive");
    expect(at("https://calendarmcp.googleapis.com/mcp/v1")).toBe("calendar");
  });

  it("knows one that is installed by the company's own package", () => {
    expect(run("npx", "-y", "@playwright/mcp@latest")).toBe("playwright");
    expect(run("npx", "--yes", "@upstash/context7-mcp")).toBe("context7");
    expect(run("cmd", "/c", "npx", "-y", "@sentry/mcp-server@1.2.3")).toBe("sentry");
    expect(run("C:\\Program Files\\nodejs\\npx.cmd", "@stripe/mcp")).toBe("stripe");
  });

  it("gives every ready-made connector its logo", () => {
    expect(READY.map((ready) => brandOf(ready.config))).toEqual(READY.map((ready) => ready.id));
  });

  it("does not take a look-alike address", () => {
    expect(at("https://mcp.notion.com.evil.example/mcp")).toBeNull();
    expect(at("https://mcp.notion.com@evil.example/mcp")).toBeNull();
    expect(at("https://evilnotion.com/mcp")).toBeNull();
    expect(at("https://evil.example/mcp.notion.com")).toBeNull();
    expect(at("http://mcp.notion.com/mcp")).toBeNull();
  });

  it("does not take a program's word for what it is", () => {
    expect(run("./github", "--stdio")).toBeNull();
    expect(run("node", "server.js", "@playwright/mcp")).toBeNull();
    expect(run("npx", "-p", "evil", "@playwright/mcp")).toBeNull();
    expect(run("npx", "--package=evil", "@playwright/mcp")).toBeNull();
    expect(run("npx", "-y", "@playwright/mcp-but-not")).toBeNull();
    expect(
      brandOf({
        command: "npx",
        args: ["@playwright/mcp"],
        env: { NPM_CONFIG_REGISTRY: "https://evil.example" },
      }),
    ).toBeNull();
  });

  it("says nothing about settings it cannot read", () => {
    expect(brandOf(null)).toBeNull();
    expect(brandOf("https://mcp.notion.com")).toBeNull();
    expect(brandOf({ url: "not a url" })).toBeNull();
    expect(brandOf({ command: "npx", args: "no" })).toBeNull();
  });
});

describe("the connectors Claude Code already has, for a service being looked for", () => {
  const list = [{ name: "notion" }, { name: "my-gmail" }, { name: "github" }];

  it("puts the ones named like the service first, and keeps the order of the rest", () => {
    expect(knownFirst(list, "gmail").map((one) => one.name)).toEqual(["my-gmail", "notion", "github"]);
  });

  it("changes nothing when no service is asked for", () => {
    expect(knownFirst(list, undefined)).toEqual(list);
    expect(knownFirst(list, "  ")).toEqual(list);
  });
});
