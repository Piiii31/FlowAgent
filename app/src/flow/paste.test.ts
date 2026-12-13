import { describe, expect, it } from "vitest";
import hello from "../../../examples/flows/hello.md?raw";
import { looksLikeFlow } from "./paste";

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
