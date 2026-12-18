import { describe, expect, it } from "vitest";
import { dropNotice, dropped } from "./dropped";

describe("files dropped on the window", () => {
  it("takes the flow file and leaves the rest", () => {
    expect(dropped(["C:\\a\\notes.txt", "C:\\a\\weekly.md"])).toEqual({
      path: "C:\\a\\weekly.md",
      n8n: [],
      left: ["C:\\a\\notes.txt"],
    });
  });

  it("knows a flow file by .md or .markdown, in any case", () => {
    expect(dropped(["/x/Flow.MD"]).path).toBe("/x/Flow.MD");
    expect(dropped(["/x/flow.markdown"]).path).toBe("/x/flow.markdown");
    expect(dropped(["/x/flow.mdx"]).path).toBeNull();
    expect(dropped(["/x/md"]).path).toBeNull();
  });

  it("opens the first flow file, and counts the other flow files as left", () => {
    expect(dropped(["/x/a.md", "/x/b.md"])).toEqual({ path: "/x/a.md", n8n: [], left: ["/x/b.md"] });
  });

  it("finds nothing in nothing", () => {
    expect(dropped([])).toEqual({ path: null, n8n: [], left: [] });
  });
});

describe("what to tell the person", () => {
  it("says nothing when the one file is shown", () => {
    expect(dropNotice(dropped(["/x/a.md"]))).toBeNull();
  });

  it("explains a drop that held no flow file", () => {
    expect(dropNotice(dropped(["/x/a.png"]))).toEqual({
      kind: "error",
      text: "Noon opens flow files (.md) and n8n workflow files (.json).",
    });
  });

  it("says how many were left out, as one flow opens at a time", () => {
    expect(dropNotice(dropped(["/x/a.md", "/x/b.md", "/x/c.png"]))).toEqual({
      kind: "info",
      text: "Showing a.md. 2 other files were left out: drop them one at a time.",
    });
    expect(dropNotice(dropped(["/x/a.md", "/x/b.md"]))?.text).toBe(
      "Showing a.md. 1 other file was left out: drop it on its own.",
    );
  });
});

describe("n8n workflow files", () => {
  it("takes every .json file when no flow file came with them", () => {
    expect(dropped(["/x/a.json", "/x/b.JSON", "/x/c.png"])).toEqual({
      path: null,
      n8n: ["/x/a.json", "/x/b.JSON"],
      left: ["/x/c.png"],
    });
  });

  it("opens the flow file first when both came, and leaves the json aside", () => {
    expect(dropped(["/x/a.md", "/x/b.json"])).toEqual({ path: "/x/a.md", n8n: [], left: ["/x/b.json"] });
  });

  it("says nothing when only n8n files came, and counts what was left out", () => {
    expect(dropNotice(dropped(["/x/a.json", "/x/b.json"]))).toBeNull();
    expect(dropNotice(dropped(["/x/a.json", "/x/c.png"]))).toEqual({
      kind: "info",
      text: "Reading 1 n8n file. 1 other file was left out.",
    });
  });
});
