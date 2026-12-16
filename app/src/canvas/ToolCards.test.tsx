import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { flowUses, toolCards, type ModelCard } from "../flow/cards";
import { emptyFlow } from "../flow/graph";
import type { FlowNode, McpServer } from "../flow/types";
import { ToolCards, type CardsData } from "./ToolCards";
import { UsesStrip } from "./UsesStrip";

const GMAIL = { type: "http", url: "https://gmailmcp.googleapis.com/mcp/v1" };
const servers: McpServer[] = [
  { name: "gmail", config: GMAIL },
  { name: "mine", config: { command: "x", args: [] } },
];
const node = { id: "a", type: "agent", prompt: "x", mcp: ["gmail", "mine"] } as FlowNode;
const model: ModelCard = {
  provider: "Claude",
  providerId: "claude",
  id: "sonnet",
  model: "Sonnet",
  family: "sonnet",
  effort: "High",
  tone: "ok",
};

const cards = (over: Partial<CardsData> = {}, states = {}): CardsData => ({
  model,
  tools: toolCards(node, servers, states),
  programs: [],
  onProgram: () => {},
  more: [],
  onModel: () => {},
  onCheck: () => {},
  onKeys: () => {},
  ...over,
});
const html = (data: CardsData) => renderToStaticMarkup(<ToolCards step="a" cards={data} />);

describe("ToolCards", () => {
  it("shows the model first, then each connector, in a list a screen reader can walk", () => {
    const out = html(cards());
    expect(out).toContain('aria-label="What a uses"');
    expect(out.indexOf("Model of a: ")).toBeLessThan(out.indexOf("Connector "));
    expect(out).toContain("Claude · High");
    expect(out.match(/<li/g)).toHaveLength(3);
  });

  it("says what a known connector is for, and its state in words", () => {
    const out = html(cards({}, { gmail: { status: "connected", missing: [] } }));
    expect(out).toContain("Read mail · Send mail");
    expect(out).toContain(", Connected");
    // One it does not know has nothing to say but its name.
    expect(out).toContain(", Checking");
  });

  it("turns a connector that cannot work red, and says why instead of what it is for", () => {
    const out = html(cards({}, { gmail: { status: "missing-key", missing: ["TOKEN"] } }));
    expect(out).toContain('data-tone="bad"');
    expect(out).toContain("Missing key");
    expect(out).not.toContain("Read mail · Send mail");
  });

  it("offers to add a connector only while the flow can change", () => {
    expect(html(cards())).not.toContain("Add a connector to a");
    expect(html(cards({ onAdd: () => {}, onNew: () => {} }))).toContain("Add a connector to a");
  });

  it("draws nothing for a step with nothing to show", () => {
    expect(html(cards({ model: null, tools: [] }))).toBe("");
  });

  it("still lets a debate, which asks no model of its own, add a connector", () => {
    const out = html(cards({ model: null, tools: [], onAdd: () => {}, onNew: () => {} }));
    expect(out).toContain("Add a connector to a");
    expect(out).not.toContain("Model of a");
  });
});

describe("UsesStrip", () => {
  const flow = (states = {}) => {
    const base = emptyFlow();
    return flowUses(
      {
        ...base,
        meta: { ...base.meta, requires: { skills: [], mcp: servers } },
        graph: { nodes: [node], edges: [] },
      },
      states,
    );
  };

  it("names what the flow uses", () => {
    const out = renderToStaticMarkup(<UsesStrip uses={flow()} onConnect={() => {}} />);
    expect(out).toContain("This flow uses");
    expect(out).toContain('aria-label="This flow uses Gmail and mine"');
  });

  it("gives one that cannot work a Connect button, and others none", () => {
    const out = renderToStaticMarkup(
      <UsesStrip uses={flow({ gmail: { status: "needs-auth", missing: [] } })} onConnect={() => {}} />,
    );
    expect(out.match(/>Connect</g)).toHaveLength(1);
    expect(out).toContain('aria-label="Connect Gmail"');
    expect(out).toContain("Needs sign-in");
  });

  it("is not there when the flow uses nothing outside", () => {
    expect(renderToStaticMarkup(<UsesStrip uses={[]} onConnect={() => {}} />)).toBe("");
  });
});

describe("a model whose provider is not set up", () => {
  const missing: ModelCard = {
    provider: "OpenAI",
    providerId: "openai",
    id: "openai:gpt-5",
    model: "gpt-5",
    family: "other",
    tone: "bad",
    problem: "Needs a key",
  };

  it("turns the model card red and says what is missing, in place of the provider", () => {
    const out = html(cards({ model: missing }));
    expect(out).toContain('data-tone="bad"');
    expect(out).toContain("Needs a key");
    expect(out).toContain("Open Settings to set it up");
    expect(out).not.toContain(">OpenAI<");
  });

  it("is listed in the strip with a Set up button, and a connector keeps Connect", () => {
    const base = emptyFlow();
    const uses = flowUses(
      {
        ...base,
        meta: { ...base.meta, requires: { skills: [], mcp: servers } },
        graph: {
          nodes: [{ id: "a", type: "agent", prompt: "x", model: "openai:gpt-5", mcp: ["gmail"] } as FlowNode],
          edges: [],
        },
      },
      { gmail: { status: "needs-auth", missing: [] } },
      { openai: { ready: false, word: "Needs a key" } },
    );
    const out = renderToStaticMarkup(<UsesStrip uses={uses} onConnect={() => {}} />);
    expect(out).toContain('aria-label="Set up OpenAI"');
    expect(out).toContain("Needs a key");
    expect(out).toContain('aria-label="Connect Gmail"');
    expect(out).toContain('data-provider="openai"');
  });
});

describe("programs from GitHub", () => {
  const program = (over = {}) => ({
    name: "lead-finder",
    repo: "someone/lead-finder",
    about: "Finds leads",
    installed: false as boolean | undefined,
    missing: [],
    tone: "bad" as const,
    word: "Not installed",
    ...over,
  });

  it("shows a program that is not installed in red, with what is wrong, not what it is", () => {
    const out = html(cards({ programs: [program()] }));
    expect(out).toContain("Program used by a: ");
    expect(out).toContain("lead-finder");
    expect(out).toContain("<span>Not installed</span>");
    expect(out).not.toContain("<span>Finds leads</span>");
  });

  it("says what a program that is ready does", () => {
    const out = html(cards({ programs: [program({ installed: true, tone: "ok", word: "Ready" })] }));
    expect(out).toContain("<span>Finds leads</span>");
  });

  it("is a card of its own even for a step that asks for no model and has no connector", () => {
    const out = html(cards({ model: null, tools: [], programs: [program()] }));
    expect(out).toContain("lead-finder");
    expect(out.match(/<li/g)).toHaveLength(1);
  });

  it("puts the program's repository in its tooltip, as text", () => {
    const out = html(cards({ programs: [program({ about: "<img src=x onerror=alert(1)>" })] }));
    expect(out).toContain("github.com/someone/lead-finder");
    expect(out).not.toContain("<img src=x");
    expect(out).toContain("&lt;img src=x");
  });
});
