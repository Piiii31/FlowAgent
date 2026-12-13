import { describe, expect, it } from "vitest";
import { appDropNotice, dropNotice, dropped, droppedApp } from "./dropped";

describe("files dropped on the window", () => {
  it("takes the flow file and leaves the rest", () => {
    expect(dropped(["C:\\a\\notes.txt", "C:\\a\\weekly.md"])).toEqual({
      path: "C:\\a\\weekly.md",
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
    expect(dropped(["/x/a.md", "/x/b.md"])).toEqual({ path: "/x/a.md", left: ["/x/b.md"] });
  });

  it("finds nothing in nothing", () => {
    expect(dropped([])).toEqual({ path: null, left: [] });
  });
});

describe("what to tell the person", () => {
  it("says nothing when the one file is shown", () => {
    expect(dropNotice(dropped(["/x/a.md"]))).toBeNull();
  });

  it("explains a drop that held no flow file", () => {
    expect(dropNotice(dropped(["/x/a.png"]))).toEqual({
      kind: "error",
      text: "FlowAgent opens flow files, which end in .md, and apps, which end in .flowapp.",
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

describe("an app dropped on the window", () => {
  it("is found by .flowapp, in any case", () => {
    expect(droppedApp(["/x/a.md", "/x/Shop.FLOWAPP"])).toBe("/x/Shop.FLOWAPP");
    expect(droppedApp(["/x/a.md", "/x/a.flowapp.zip"])).toBeNull();
  });

  it("is looked at alone, and the rest is said to be left", () => {
    expect(appDropNotice("/x/Shop.flowapp", ["/x/Shop.flowapp"])).toBeNull();
    expect(appDropNotice("/x/Shop.flowapp", ["/x/Shop.flowapp", "/x/a.md"])).toEqual({
      kind: "info",
      text: "Looking at Shop.flowapp. Drop the other files on their own.",
    });
  });
});
