import { describe, expect, it } from "vitest";
import type { AppInfo, Offer } from "../api";
import {
  addLine,
  appLetter,
  appLine,
  builtText,
  fileLines,
  offerWords,
  pinnedApps,
  siteQuestion,
  sitesLine,
  togglePin,
  waitingSites,
} from "./apps";

const app = (over: Partial<AppInfo>): AppInfo => ({
  id: "crm",
  name: "Customers",
  description: "",
  version: 1,
  sites: [],
  allowedSites: [],
  buttons: [],
  hasData: false,
  changed: 0,
  previous: null,
  received: false,
  ...over,
});

describe("appLine", () => {
  it("says the version and when it last changed", () => {
    const now = 10 * 86_400 * 1000;
    expect(appLine(app({ version: 2, changed: 7 * 86_400 }), now)).toBe("Version 2, changed 3 days ago");
  });
});

describe("appLetter", () => {
  it("is the first letter of the name, large", () => {
    expect(appLetter("éclair counter")).toBe("É");
    expect(appLetter("  crm")).toBe("C");
    expect(appLetter("")).toBe("?");
  });
});

describe("pinned apps", () => {
  it("are pinned at the end and taken out where they are", () => {
    expect(togglePin([], "crm")).toEqual(["crm"]);
    expect(togglePin(["a", "crm", "b"], "crm")).toEqual(["a", "b"]);
  });

  it("show in the order they were pinned, without those that are gone", () => {
    const list = [app({ id: "b" }), app({ id: "a" })];
    expect(pinnedApps(list, ["a", "gone", "b"]).map((one) => one.id)).toEqual(["a", "b"]);
  });
});

const built = (summary: string, costUsd: number, more = {}) => ({
  summary,
  costUsd,
  newFiles: [],
  newSites: [],
  newActions: [],
  ...more,
});

describe("what is said when an app is ready", () => {
  it("is what it does, and what it cost", () => {
    expect(builtText(built("Adds numbers.", 0.138))).toBe("Adds numbers. It cost $0.14.");
    expect(builtText(built("Adds numbers.", 0.002))).toBe("Adds numbers. It cost under $0.01.");
  });

  it("says nothing about money when none was counted", () => {
    expect(builtText(built("Adds numbers.", 0))).toBe("Adds numbers.");
    expect(builtText(built("", 0.5))).toBe("It cost $0.50.");
  });

  it("names the sites and actions that are new", () => {
    const more = { newSites: ["api.example.com"], newActions: ["add_one", "list_all"] };
    expect(builtText(built("Adds numbers.", 0, more))).toBe(
      "Adds numbers. It asks to reach api.example.com. New actions for flows: add_one, list_all.",
    );
  });
});

describe("what is said while an app is built", () => {
  it("adds each new line once", () => {
    const lines = addLine(addLine([], "Writing app.js"), "Writing app.js");
    expect(lines).toEqual(["Writing app.js"]);
  });

  it("keeps only the last few", () => {
    const lines = ["a", "b", "c", "d", "e"].reduce(addLine, [] as string[]);
    expect(lines).toEqual(["b", "c", "d", "e"]);
  });
});

describe("apps from someone else", () => {
  it("are marked in the list", () => {
    const now = 10 * 86_400 * 1000;
    expect(appLine(app({ received: true, changed: 7 * 86_400 }), now)).toBe(
      "Version 1, changed 3 days ago, from someone else",
    );
  });

  it("have their new files named after a change", () => {
    expect(builtText(built("Adds numbers.", 0, { newFiles: ["notes.js", "more.css"] }))).toBe(
      "Adds numbers. New files: notes.js, more.css.",
    );
  });
});

const offer = (over: Partial<Offer>): Offer => ({
  token: "t",
  name: "Customers",
  description: "Who to call.",
  version: 2,
  files: ["app.js", "index.html", "tests.js"],
  sites: [],
  hasData: false,
  bytes: 2048,
  relation: "new",
  canCombine: false,
  yours: null,
  added: [],
  removed: [],
  changed: [],
  ...over,
});
const mine = { id: "crm", name: "My customers", version: 1 };
const said = (over: Partial<Offer>) => offerWords(offer(over)).lines.join(" ");

describe("what is said about an app in a file", () => {
  it("offers to add a new one, saying nothing runs yet", () => {
    const words = offerWords(offer({}));
    expect(words.title).toBe("Add Customers?");
    expect(said({})).toContain("Nothing in it runs until you open it");
    expect(words.take).toEqual({ choice: "add", label: "Add it" });
    expect(words.no).toBe("Cancel");
    expect(said({})).not.toContain("data");
    expect(said({ hasData: true })).toContain("It comes with the data they saved.");
  });

  it("has nothing to take when it is the one they have", () => {
    const words = offerWords(offer({ relation: "same", yours: mine }));
    expect(words.title).toBe("You already have My customers");
    expect(words.take).toBeNull();
    expect(words.no).toBe("Close");
  });

  it("updates, and says the saved data stays", () => {
    const words = offerWords(offer({ relation: "update", yours: mine }));
    expect(words.title).toBe("Update My customers?");
    expect(words.take).toEqual({ choice: "replace", label: "Update" });
    expect(said({ relation: "update", yours: mine })).toContain("What you saved in it stays");
    expect(said({ relation: "update", yours: mine, hasData: true })).toContain(
      "The data in the file is not used: yours stays.",
    );
  });

  it("keeps theirs out unless asked, when the one here is newer", () => {
    const words = offerWords(offer({ relation: "older", yours: mine }));
    expect(words.title).toBe("You already have a newer My customers");
    expect(words.no).toBe("Keep mine");
    expect(words.take).toEqual({ choice: "replace", label: "Take this one" });
  });

  it("offers three ways when both changed it", () => {
    const words = offerWords(offer({ relation: "diverged", yours: mine, canCombine: true }));
    expect(words.title).toBe("You both changed My customers");
    expect(words.no).toBe("Keep mine");
    expect(words.take).toEqual({ choice: "replace", label: "Take theirs" });
    expect(words.combine).toBe(true);
    const without = { relation: "diverged" as const, yours: mine, canCombine: false };
    expect(offerWords(offer(without)).combine).toBe(false);
    expect(said(without)).toContain("cannot be put together");
  });

  it("lists what is in a new one, and what would change in one there is", () => {
    expect(fileLines(offer({}))).toEqual(["3 files, 2 KB"]);
    expect(fileLines(offer({ bytes: 3 * 1024 * 1024 }))).toEqual(["3 files, 3.0 MB"]);
    const changes = { relation: "update" as const, changed: ["index.html"], added: ["notes.js"] };
    expect(fileLines(offer({ ...changes, removed: ["old.js"] }))).toEqual([
      "Changed: index.html",
      "New: notes.js",
      "Gone: old.js",
    ]);
  });
});

describe("an app and the internet", () => {
  const wants = (allowedSites: string[]) => app({ sites: ["a.example.com", "b.example.com"], allowedSites });

  it("says nothing for an app that stays offline", () => {
    expect(sitesLine(app({}))).toBe("");
    expect(waitingSites(app({}))).toEqual([]);
  });

  it("says what it may reach and what it still asks for", () => {
    expect(sitesLine(wants([]))).toBe("Offline. It asks to reach a.example.com, b.example.com.");
    expect(sitesLine(wants(["a.example.com"]))).toBe("Can reach a.example.com. It also asks for b.example.com.");
    expect(sitesLine(wants(["a.example.com", "b.example.com"]))).toBe("Can reach a.example.com, b.example.com.");
    expect(waitingSites(wants(["a.example.com"]))).toEqual(["b.example.com"]);
  });

  it("asks again only when the app wants something it did not", () => {
    const before = siteQuestion(wants([]));
    expect(siteQuestion(wants([]))).toBe(before);
    expect(siteQuestion(app({ sites: ["a.example.com"], allowedSites: [] }))).not.toBe(before);
  });

  it("is said of an app in a file, unless there is nothing to take", () => {
    const sites = ["api.example.com"];
    const line = "It asks to reach api.example.com on the internet. Nothing is sent there unless you say yes.";
    expect(said({ sites })).toContain(line);
    expect(said({ sites, relation: "update", yours: mine })).toContain(line);
    expect(said({ sites, relation: "same", yours: mine })).not.toContain("api.example.com");
    expect(said({})).not.toContain("on the internet");
  });
});
