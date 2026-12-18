import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { findHelp, TOPICS, WORDS } from "../flow/help";
import { Help } from "./Help";

const drawn = () => renderToStaticMarkup(<Help onHints={() => {}} onGo={() => {}} />);

test("the help says nothing of apps, which were removed in 0.2", () => {
  const html = drawn();
  for (const gone of ["Build an app", "Instructions for apps", "Add from a file", "Pin to side bar"])
    expect(html).not.toContain(gone);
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
  const found = findHelp("SOMEONE Sent");
  const asked = found.topics.flatMap((topic) => topic.items.map((item) => item.ask));
  expect(asked).toContain("How do I open a flow someone sent me?");
  expect(asked).not.toContain("How do I add the next step?");
});

test("a search with no answer finds nothing", () => {
  const found = findHelp("zzzz");
  expect([found.topics, found.words, found.keys]).toEqual([[], [], []]);
});

test("the help has a topic on n8n workflows, that says what happens to keys and what is not run", () => {
  const topic = TOPICS.find((t) => t.id === "n8n");
  expect(topic?.name).toBe("Bring in n8n workflows");
  const text = topic!.items.map((i) => `${i.ask} ${i.answer}`).join("\n");
  expect(text).toMatch(/\.json/);
  expect(text).toMatch(/never imported/i);
  expect(text).toMatch(/does not run/i);
  expect(text).toMatch(/Mix with AI/);
  expect(text).toMatch(/Schedules/);
  expect(drawn()).toContain("Bring in n8n workflows");
});

test("a search for n8n finds that topic, and nothing in the help calls Noon official or compatible with it", () => {
  const found = findHelp("n8n");
  expect(found.topics.map((t) => t.id)).toContain("n8n");
  const everything = JSON.stringify(TOPICS);
  expect(everything).not.toMatch(/official|compatible with n8n/i);
});

