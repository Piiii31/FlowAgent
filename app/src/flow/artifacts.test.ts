import { describe, expect, it } from "vitest";
import { artifactsIn, kindOf, parseTable, sizeText } from "./artifacts";

const paths = (text: string) => artifactsIn(text).map((one) => one.path);

describe("what kind of file a name is", () => {
  it("goes by the ending, in any case", () => {
    expect(kindOf("a.PNG")).toBe("image");
    expect(kindOf("b.mp4")).toBe("video");
    expect(kindOf("c.mp3")).toBe("audio");
    expect(kindOf("d.pdf")).toBe("pdf");
    expect(kindOf("e.csv")).toBe("table");
    expect(kindOf("f.md")).toBe("text");
    expect(kindOf("g.xlsx")).toBe("other");
    expect(kindOf("h.exe")).toBeNull();
    expect(kindOf("no-ending")).toBeNull();
  });
});

describe("the files an answer says it made", () => {
  it("finds a path alone on a line, with spaces in it", () => {
    expect(paths("Done.\n\nout/My Picture 1.png\n\nA picture of a cat.")).toEqual(["out/My Picture 1.png"]);
  });

  it("reads a line that says where it was saved", () => {
    expect(paths("Saved to: C:\\work\\cat.png")).toEqual(["C:\\work\\cat.png"]);
    expect(paths("File: `report.pdf`")).toEqual(["report.pdf"]);
  });

  it("finds the target of a Markdown picture or link, and a path in backticks", () => {
    expect(paths("Here: ![a cat](images/cat.jpg) and [the data](data/rows.csv).")).toEqual([
      "images/cat.jpg",
      "data/rows.csv",
    ]);
    expect(paths("I wrote `notes/summary.csv` for you.")).toEqual(["notes/summary.csv"]);
  });

  it("finds a bare path inside a sentence, without the full stop that ends it", () => {
    expect(paths("The video is at clips/final.mp4.")).toEqual(["clips/final.mp4"]);
  });

  it("lists a file once, however many times it is named, in the order it first appears", () => {
    expect(paths("b.png\n![x](b.png)\n`a.png`\nb.png")).toEqual(["b.png", "a.png"]);
  });

  it("does not take two paths in one sentence for one path", () => {
    expect(paths("Saved to: out/a.png and out/b.png")).toEqual(["out/a.png", "out/b.png"]);
  });

  it("does not offer a text file only because a sentence mentions it", () => {
    expect(paths("I changed README.md and `src/data.json`, see notes.txt.")).toEqual([]);
    expect(paths("notes/plan.md")).toEqual(["notes/plan.md"]);
  });

  it("never offers a web address, an encoded picture or a file that could run", () => {
    const text = [
      "See https://example.com/cat.png and www.example.com/a.mp4",
      "![x](data:image/png;base64,AAAA)",
      "Run setup.exe or script.ps1 or run.bat",
      "![z](https://example.com/x.jpg)",
    ].join("\n");
    expect(paths(text)).toEqual([]);
  });

  it("keeps only a few, and nothing when there is nothing", () => {
    const many = Array.from({ length: 12 }, (_, at) => `pic${at}.png`).join("\n");
    expect(paths(many)).toHaveLength(8);
    expect(paths("Just words, no files.")).toEqual([]);
    expect(paths("")).toEqual([]);
  });

  it("says what each one is", () => {
    expect(artifactsIn("a.mp3\nb.csv")).toEqual([
      { path: "a.mp3", kind: "audio" },
      { path: "b.csv", kind: "table" },
    ]);
  });
});

describe("a table in text", () => {
  it("is read by its commas, with quotes and a comma inside a quote", () => {
    const table = parseTable('name,note\n"Smith, J","said ""hi"""\nLee,ok\n');
    expect(table.rows).toEqual([
      ["name", "note"],
      ["Smith, J", 'said "hi"'],
      ["Lee", "ok"],
    ]);
    expect(table.cut).toBe(false);
  });

  it("is read by tabs when the first line has tabs and no commas", () => {
    expect(parseTable("a\tb\n1\t2").rows).toEqual([
      ["a", "b"],
      ["1", "2"],
    ]);
  });

  it("is cut to a number of rows and columns, and says so", () => {
    const rows = Array.from({ length: 80 }, (_, at) => `${at},x`).join("\n");
    const table = parseTable(rows, 50, 12);
    expect(table.rows).toHaveLength(50);
    expect(table.cut).toBe(true);
    expect(parseTable("1,2,3,4,5", 5, 2).rows[0]).toEqual(["1", "2"]);
  });

  it("copes with windows line ends and a missing last newline", () => {
    expect(parseTable("a,b\r\n1,2").rows).toEqual([
      ["a", "b"],
      ["1", "2"],
    ]);
  });
});

describe("a size in words", () => {
  it("uses the biggest unit that keeps it short", () => {
    expect(sizeText(900)).toBe("900 bytes");
    expect(sizeText(2048)).toBe("2 KB");
    expect(sizeText(5 * 1024 * 1024 + 300 * 1024)).toBe("5.3 MB");
  });
});
