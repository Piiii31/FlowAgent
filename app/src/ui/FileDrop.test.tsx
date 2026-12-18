import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { FileDrop } from "./FileDrop";

const draw = (props: Partial<Parameters<typeof FileDrop>[0]> = {}) =>
  renderToStaticMarkup(
    <FileDrop
      name="photo"
      label="Photo to fix"
      kind="image"
      value=""
      folder="/work"
      onChange={() => {}}
      {...props}
    />,
  );

describe("the box for a question answered with a file", () => {
  it("asks for what the question wants, in plain words", () => {
    expect(draw()).toContain("Drop a picture here");
    expect(draw()).toContain("Choose a picture");
    expect(draw({ kind: "pdf", label: "Paper" })).toContain("Drop a PDF here");
    expect(draw({ kind: "folder", label: "Where" })).toContain("Drop a folder here");
  });

  it("can be found by the name of its question when something is dropped", () => {
    expect(draw()).toContain('data-drop-input="photo"');
  });

  it("shows the file's name, not its whole path, once it has one", () => {
    const html = draw({ value: "C:\\Users\\me\\Pictures\\cat.png" });
    expect(html).toContain("cat.png");
    expect(html).toContain("Change");
    expect(html).toContain("Clear Photo to fix");
    expect(html).not.toContain("Choose a picture");
  });

  it("lights up while something is dragged over the window, and more over this box", () => {
    expect(draw({ dragging: true })).toContain("ready");
    expect(draw({ dragging: true, over: true })).toContain("over");
    expect(draw()).not.toContain("ready");
  });

  it("always has a way to type a path instead", () => {
    expect(draw()).toContain("Type a path for Photo to fix");
  });
});
