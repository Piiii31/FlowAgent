import { describe, expect, it } from "vitest";
import { OUTPUT_CHOICES, savedName, whatToShow } from "./output";

describe("what an output step shows", () => {
  it("shows plain words as words", () => {
    expect(whatToShow("The report is ready and it looks fine.")).toEqual({ how: "words" });
    expect(whatToShow("")).toEqual({ how: "words" });
  });

  it("shows a file a step says it made, as the file, when left to decide", () => {
    const shown = whatToShow("I drew it.\n\nSaved to: out/cat.png");
    expect(shown.how).toBe("files");
    if (shown.how === "files") expect(shown.files).toEqual([{ path: "out/cat.png", kind: "image" }]);
  });

  it("keeps to words when asked for words, even when a file is named", () => {
    expect(whatToShow("Saved to: out/cat.png", "text")).toEqual({ how: "words" });
  });

  it("looks for the kind it was asked for", () => {
    const text = "Saved to: notes.csv\n\nout/cat.png";
    const shown = whatToShow(text, "image");
    expect(shown).toMatchObject({ how: "files" });
    if (shown.how === "files") {
      expect(shown.files.map((f) => f.path)).toEqual(["out/cat.png"]);
      expect(shown.note).toBeUndefined();
    }
  });

  it("says so when it found other files and not the kind asked for", () => {
    const shown = whatToShow("Saved to: notes.csv", "image");
    expect(shown.how).toBe("files");
    expect(shown.note).toContain("a picture");
  });

  it("falls back to the words, and says why, when no file was named", () => {
    const shown = whatToShow("All done, nothing to see.", "pdf");
    expect(shown.how).toBe("words");
    expect(shown.note).toContain("a PDF");
  });

  it("offers every way of showing, each with a line to say what it means", () => {
    expect(OUTPUT_CHOICES.map((c) => c.value)).toEqual(["auto", "text", "image", "video", "audio", "table", "pdf", "file"]);
    for (const choice of OUTPUT_CHOICES) expect(choice.about.length).toBeGreaterThan(5);
  });

  it("offers a plain name when saving, never one with a folder in it", () => {
    expect(savedName("report.pdf")).toBe("report.pdf");
    expect(savedName(undefined)).toBe("result.md");
    expect(savedName("../x.png")).toBe("result.md");
    expect(savedName("  ")).toBe("result.md");
  });
});
