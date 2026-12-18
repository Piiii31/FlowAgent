import { describe, expect, it } from "vitest";
import { chooser, dropTarget, dropWords, fileName, fits, isLocal } from "./files";

describe("questions answered with a file", () => {
  it("knows which kinds are answered by dropping or choosing", () => {
    for (const kind of ["path", "file", "image", "pdf", "folder"] as const) expect(isLocal(kind)).toBe(true);
    expect(isLocal("text")).toBe(false);
    expect(isLocal("url")).toBe(false);
  });

  it("names a file from either kind of path", () => {
    expect(fileName("C:\\Users\\me\\Pictures\\cat.PNG")).toBe("cat.PNG");
    expect(fileName("/home/me/report.pdf")).toBe("report.pdf");
    expect(fileName("/home/me/work/")).toBe("work");
  });

  it("only takes a picture for a picture and a PDF for a PDF", () => {
    expect(fits("image", "C:\\a\\cat.PNG")).toBe(true);
    expect(fits("image", "/a/cat.webp")).toBe(true);
    expect(fits("image", "/a/report.pdf")).toBe(false);
    expect(fits("pdf", "/a/Report.PDF")).toBe(true);
    expect(fits("pdf", "/a/cat.png")).toBe(false);
    expect(fits("file", "/a/anything.xyz")).toBe(true);
    expect(fits("folder", "/a/work")).toBe(true);
    expect(fits("path", "/a/work")).toBe(true);
  });

  it("asks the system chooser for the right thing", () => {
    expect(chooser("folder")).toEqual({ directory: true });
    expect(chooser("pdf").filters?.[0].extensions).toEqual(["pdf"]);
    expect(chooser("image").filters?.[0].extensions).toContain("jpg");
    expect(chooser("file")).toEqual({});
  });

  it("says what to drop in plain words", () => {
    expect(dropWords("image").title).toBe("Drop a picture here");
    expect(dropWords("pdf").button).toBe("Choose a PDF");
    expect(dropWords("path").title).toBe("Drop a file or folder here");
  });
});

describe("which question a drop answers", () => {
  const inputs = [
    { name: "topic", kind: "text" as const },
    { name: "photo", kind: "image" as const },
    { name: "paper", kind: "pdf" as const },
    { name: "notes", kind: "file" as const },
  ];

  it("goes to the box it was dropped on, when it fits", () => {
    expect(dropTarget(inputs, {}, "/a/cat.png", "photo")).toBe("photo");
    expect(dropTarget(inputs, {}, "/a/cat.png", "notes")).toBe("notes");
  });

  it("does not put a picture in a PDF box", () => {
    expect(dropTarget(inputs, {}, "/a/cat.png", "paper")).toBe("photo");
  });

  it("finds the right empty box without being told", () => {
    expect(dropTarget(inputs, {}, "/a/report.pdf")).toBe("paper");
    expect(dropTarget(inputs, {}, "/a/cat.png")).toBe("photo");
    expect(dropTarget(inputs, { photo: "/x.png" }, "/a/cat.png")).toBe("notes");
  });

  it("never fills a text question", () => {
    expect(dropTarget([{ name: "topic", kind: "text" }], {}, "/a/cat.png")).toBeNull();
  });

  it("replaces the first box that fits when all are full", () => {
    expect(dropTarget(inputs, { photo: "/x.png", paper: "/y.pdf", notes: "/z.txt" }, "/a/cat.png")).toBe("photo");
  });
});
