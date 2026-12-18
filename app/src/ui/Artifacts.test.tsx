import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import type { ArtifactFile } from "../api";
import { ArtifactBody, Artifacts } from "./Artifacts";
import { Reader } from "./Reader";

const file = (over: Partial<ArtifactFile>): ArtifactFile => ({
  name: "cat.png",
  path: "C:/work/cat.png",
  kind: "image",
  mime: "image/png",
  bytes: 4,
  openable: true,
  data: "iVBORw==",
  text: null,
  note: null,
  ...over,
});

describe("a file a step made, shown as what it is", () => {
  test("a picture is drawn, with the file's name as its description", () => {
    const html = renderToStaticMarkup(<ArtifactBody file={file({})} />);
    expect(html).toContain('<img');
    expect(html).toContain('src="data:image/png;base64,iVBORw=="');
    expect(html).toContain("cat.png, made by this step");
  });

  test("a video and a sound get a player, and nothing is played by itself", () => {
    const video = renderToStaticMarkup(
      <ArtifactBody file={file({ kind: "video", mime: "video/mp4", name: "a.mp4" })} />,
    );
    const sound = renderToStaticMarkup(
      <ArtifactBody file={file({ kind: "audio", mime: "audio/mpeg", name: "a.mp3" })} />,
    );
    expect(video).toContain("<video");
    expect(video).toContain("controls");
    expect(sound).toContain("<audio");
    expect(video + sound).not.toContain("autoplay");
  });

  test("a table is cells of plain text with a header row, and markup in it stays text", () => {
    const html = renderToStaticMarkup(
      <ArtifactBody
        file={file({ kind: "table", mime: "text/csv", name: "t.csv", data: null, text: "name,note\n<b>x</b>,2\n" })}
      />,
    );
    expect(html).toContain('<th scope="col">name</th>');
    expect(html).toContain("&lt;b&gt;x&lt;/b&gt;");
    expect(html).not.toContain("<b>");
  });

  test("a text is shown as it is written", () => {
    const html = renderToStaticMarkup(
      <ArtifactBody file={file({ kind: "text", name: "n.md", data: null, text: "# Title <script>" })} />,
    );
    expect(html).toContain("# Title &lt;script&gt;");
    expect(html).not.toContain("<script>");
  });

  test("a file with nothing to show draws nothing of its own", () => {
    expect(renderToStaticMarkup(<ArtifactBody file={file({ kind: "pdf", data: null })} />)).toBe("");
    expect(renderToStaticMarkup(<ArtifactBody file={file({ data: null })} />)).toBe("");
  });
});

describe("where the files are looked for", () => {
  const answer = "Done.\n\nout/cat.png";

  test("nothing is drawn when the folder is not known, or the answer names no file", () => {
    expect(renderToStaticMarkup(<Artifacts text={answer} />)).toBe("");
    expect(renderToStaticMarkup(<Artifacts text="Just words." folder="C:/work" />)).toBe("");
  });

  test("a file the answer names is looked for in the folder", () => {
    const html = renderToStaticMarkup(<Artifacts text={answer} folder="C:/work" />);
    expect(html).toContain('aria-label="Files this step made"');
    expect(html).toContain("Looking for out/cat.png");
  });

  test("an answer asks for its files only when it is told to", () => {
    const quiet = renderToStaticMarkup(<Reader text={answer} mode="preview" />);
    const asked = renderToStaticMarkup(<Reader text={answer} mode="preview" files="C:/work" />);
    const source = renderToStaticMarkup(<Reader text={answer} mode="markdown" files="C:/work" />);
    expect(quiet).not.toContain("Files this step made");
    expect(asked).toContain("Files this step made");
    expect(source).not.toContain("Files this step made");
  });
});
