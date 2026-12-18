import { describe, expect, it } from "vitest";
import hello from "../../../examples/flows/hello.md?raw";
import { looksLikeFlow, looksLikeN8n } from "./paste";

describe("telling a flow from other text", () => {
  it("knows a flow file, whatever its line ends", () => {
    expect(looksLikeFlow(hello)).toBe(true);
    expect(looksLikeFlow(hello.replace(/\r?\n/g, "\r\n"))).toBe(true);
    expect(looksLikeFlow(`﻿\n${hello}`)).toBe(true);
  });

  it("leaves a plain note and a README with a code block alone", () => {
    expect(looksLikeFlow("Remember to buy milk")).toBe(false);
    expect(looksLikeFlow("# Tool\n\n```flow\nnodes: []\n```\n")).toBe(false);
    expect(looksLikeFlow("---\ntitle: Post\n---\nflowagent: 1\n")).toBe(false);
    expect(looksLikeFlow("")).toBe(false);
  });
});

describe("an n8n workflow pasted as text", () => {
  const one = '{"name":"A","nodes":[{"name":"x","type":"n8n-nodes-base.set"}],"connections":{}}';

  it("is a workflow, a wrapped one, or a list of them", () => {
    expect(looksLikeN8n(one)).toBe(true);
    expect(looksLikeN8n(`{"workflow":${one}}`)).toBe(true);
    expect(looksLikeN8n(`[${one},${one}]`)).toBe(true);
    expect(looksLikeN8n(`\ufeff  ${one}  `)).toBe(true);
  });

  it("is not other JSON, other text, or a flow", () => {
    expect(looksLikeN8n('{"nodes":[]}')).toBe(false);
    expect(looksLikeN8n('{"name":"a"}')).toBe(false);
    expect(looksLikeN8n("[]")).toBe(false);
    expect(looksLikeN8n("not json {")).toBe(false);
    expect(looksLikeN8n("---\nflowagent: 1\n---\n")).toBe(false);
    expect(looksLikeN8n("")).toBe(false);
  });
});
