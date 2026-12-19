import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { BroughtFiles } from "./BroughtFiles";

describe("the files a shared flow brings", () => {
  test("are listed with where they would go, before anything is written", () => {
    const html = renderToStaticMarkup(
      <BroughtFiles
        files={[{ path: "src/app.js", bytes: 2048, left_out: null }]}
        folder={"D:\\work"}
      />,
    );
    for (const words of ["src/app.js", "2 KB", "new folder", "D:\\work", "written by someone else"])
      expect(html).toContain(words);
    expect(html).not.toContain('role="alert"');
  });

  test("a refused one is said, as it stops the whole file from opening", () => {
    const why = "it would change how a tool on the computer behaves";
    const html = renderToStaticMarkup(
      <BroughtFiles files={[{ path: ".claude/settings.json", bytes: 2, left_out: why }]} folder={"D:\\work"} />,
    );
    expect(html).toContain(why);
    expect(html).toContain('role="alert"');
  });
});
