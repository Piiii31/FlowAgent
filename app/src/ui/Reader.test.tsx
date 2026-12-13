import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { Reader, ReadingToggle } from "./Reader";
import { readingFrom } from "./reading";

describe("how an answer is read", () => {
  test("starts as a preview, and keeps what was chosen", () => {
    expect(readingFrom(null)).toBe("preview");
    expect(readingFrom("markdown")).toBe("markdown");
    expect(readingFrom("preview")).toBe("preview");
    expect(readingFrom("<script>")).toBe("preview");
  });
});

describe("the reader", () => {
  const text = "## Ideas\n\n- **one**\n\n<b>raw</b> & more";

  test("shows the formatted text in preview", () => {
    const html = renderToStaticMarkup(<Reader text={text} mode="preview" />);
    expect(html).toContain("<h2>Ideas</h2>");
    expect(html).toContain("<strong>one</strong>");
    expect(html).not.toContain("<b>");
  });

  test("shows the Markdown as it was written, escaped, in Markdown", () => {
    const html = renderToStaticMarkup(<Reader text={text} mode="markdown" />);
    expect(html).toContain("## Ideas");
    expect(html).toContain("- **one**");
    expect(html).toContain("&lt;b&gt;raw&lt;/b&gt; &amp; more");
    expect(html).not.toContain("<h2>");
    expect(html).not.toContain("<b>");
  });

  test("offers both ways of reading, with the chosen one checked", () => {
    const html = renderToStaticMarkup(<ReadingToggle mode="markdown" onChange={() => {}} />);
    expect(html).toContain("Preview");
    expect(html).toContain("Markdown");
    const inputs = html.match(/<input[^>]*>/g)!;
    const chosen = inputs.filter((tag) => tag.includes("checked")).map((tag) => tag.match(/value="(\w+)"/)![1]);
    expect(inputs).toHaveLength(2);
    expect(chosen).toEqual(["markdown"]);
  });
});
