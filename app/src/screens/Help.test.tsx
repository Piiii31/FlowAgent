import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { findHelp, TOPICS, WORDS } from "../flow/help";
import { Help } from "./Help";

const drawn = () => renderToStaticMarkup(<Help onHints={() => {}} onGo={() => {}} />);

test("the help says how to make, share and use apps, by the names on the buttons", () => {
  const html = drawn();
  for (const name of [
    "Build an app",
    "Instructions for apps",
    "Include my data",
    "Add from a file",
    "May change data",
    "Undo changes to",
    "Choose flow",
    "Allow internet",
    "Pin to side bar",
  ]) {
    expect(html).toContain(name);
  }
});

test("the help is a page that starts with three steps and can be searched", () => {
  const html = drawn();
  expect(html).toContain("<main");
  expect(html).not.toContain("<dialog");
  expect(html).toContain("Start here");
  expect(html).toContain('aria-label="Search the help"');
  expect(html).toContain("Show hints again");
  expect(html).toContain("<svg");
  expect(html).toContain("Ctrl+Enter");
});

test("with nothing typed the search hides nothing", () => {
  const found = findHelp("  ");
  expect(found.topics).toEqual(TOPICS);
  expect(found.words).toEqual(WORDS);
});

test("the search keeps only the questions that hold every word typed", () => {
  const found = findHelp("Send APP");
  const asked = found.topics.flatMap((topic) => topic.items.map((item) => item.ask));
  expect(asked).toContain("How do I send an app to someone?");
  expect(asked).not.toContain("How do I add the next step?");
});

test("a search with no answer finds nothing", () => {
  const found = findHelp("zzzz");
  expect([found.topics, found.words, found.keys]).toEqual([[], [], []]);
});
