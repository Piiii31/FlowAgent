import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { Answer } from "./Answer";

const shown = (text: string) => renderToStaticMarkup(<Answer text={text} />);

describe("an answer written by a model", () => {
  test("is formatted", () => {
    const html = shown("## Ideas\n\n- **one**\n\n| a | b |\n|---|---|\n| 1 | 2 |");
    expect(html).toContain("<h2>Ideas</h2>");
    expect(html).toContain("<strong>one</strong>");
    expect(html).toContain("<table>");
  });

  test("cannot put its own HTML on the page", () => {
    const html = shown('<script>alert(1)</script>\n\nhi <img src=x onerror="alert(1)">');
    expect(html).not.toMatch(/<script|<img|onerror/);
    expect(html).toContain("hi");
  });

  test("loads no pictures", () => {
    const html = shown("![chart](https://example.com/c.png?secret=1)");
    expect(html).not.toContain("<img");
    expect(html).toContain("chart");
    expect(html).toContain("https://example.com/c.png?secret=1");
  });

  test("shows links as words with their address, which cannot be followed", () => {
    const html = shown("[read this](https://example.com/a) and https://example.com/b");
    expect(html).not.toContain("<a ");
    expect(html).not.toContain("href");
    expect(html).toContain("read this (https://example.com/a)");
    expect(html.split("https://example.com/b")).toHaveLength(2);
  });

  test("drops an address that would run something", () => {
    expect(shown("[x](javascript:alert(1))")).not.toContain("javascript:");
  });
});
