import { expect, test } from "vitest";
import type { Candidate, InstalledSkill } from "../api";
import {
  alreadyHere,
  attachSkill,
  finding,
  isOfficial,
  NOT_LOOKING,
  repoIn,
  stepSkills,
  SUGGESTIONS,
  suggestionsFor,
  takesSkills,
} from "./skills";
import type { Flow, FlowNode } from "./types";

test("owner/repo is a repository, plain words are a search", () => {
  expect(repoIn("anthropics/skills")).toBe("anthropics/skills");
  expect(repoIn("  obra/superpowers  ")).toBe("obra/superpowers");
  expect(repoIn("code review")).toBeNull();
  expect(repoIn("testing")).toBeNull();
});

test("a pasted GitHub address is the repository it points at", () => {
  expect(repoIn("https://github.com/obra/superpowers")).toBe("obra/superpowers");
  expect(repoIn("github.com/anthropics/skills/tree/main/skills/pdf")).toBe("anthropics/skills");
  expect(repoIn("https://github.com/obra/superpowers.git")).toBe("obra/superpowers");
  expect(repoIn("https://www.github.com/obra/superpowers/")).toBe("obra/superpowers");
});

test("an address elsewhere is not a repository", () => {
  expect(repoIn("https://example.com/obra/superpowers")).toBeNull();
  expect(repoIn("https://github.com/obra")).toBeNull();
});

test("only Anthropic's own repositories are marked official", () => {
  expect(isOfficial("anthropics/skills")).toBe(true);
  expect(isOfficial("Anthropics/skills")).toBe(true);
  expect(isOfficial("anthropics-fan/skills")).toBe(false);
  expect(isOfficial("someone/anthropics")).toBe(false);
});

test("there are a few searches to start from", () => {
  expect(SUGGESTIONS.length).toBeGreaterThanOrEqual(3);
  expect(SUGGESTIONS.every((word) => repoIn(word) === null)).toBe(true);
});

const agent = (id: string, skills?: string[]): FlowNode => ({ id, type: "agent", prompt: "Do it", skills });

const debate: FlowNode = {
  id: "argue",
  type: "debate",
  participants: [{ skills: ["pdf"] }, { role: "against" }, { skills: ["pdf", "docx"] }],
  max_rounds: 2,
  stop: "rounds",
};

const repeat: FlowNode = {
  id: "again",
  type: "loop",
  body: { nodes: [agent("write", ["docx"]), debate], edges: [] },
  max_iterations: 3,
  until: "it is good",
};

const flow = (...nodes: FlowNode[]): Flow => ({
  meta: { flowagent: 1, name: "x", description: "", requires: { skills: [], mcp: [] } },
  body: "",
  graph: { nodes, edges: [] },
});

const skill = (name: string, repo = "someone/skills", path = `skills/${name}`): Candidate => ({
  id: `${repo}/${path}`,
  repo,
  sha: "abc",
  path,
  name,
  about: "",
  stars: 0,
  official: false,
  files: ["SKILL.md"],
  risky: [],
  notes: [],
  warnings: [],
  instructions: "",
});

test("the skills on a step are its own, its speakers', or those of the steps inside it", () => {
  expect(stepSkills(agent("write", ["docx", "pdf"]))).toEqual(["docx", "pdf"]);
  expect(stepSkills(agent("write"))).toEqual([]);
  expect(stepSkills(debate)).toEqual(["pdf", "docx"]);
  expect(stepSkills(repeat)).toEqual(["docx", "pdf"]);
  expect(stepSkills({ id: "stop", type: "checkpoint" })).toEqual([]);
});

test("only an agent step and a debate can be given a skill", () => {
  expect(takesSkills(agent("write"))).toBe(true);
  expect(takesSkills(debate)).toBe(true);
  expect(takesSkills(repeat)).toBe(false);
  expect(takesSkills({ id: "stop", type: "checkpoint" })).toBe(false);
});

test("a skill is given to the step, once, wherever it is", () => {
  const made = attachSkill(flow(agent("write", ["pdf"]), agent("check")), "write", "docx");
  expect(made.graph.nodes.map(stepSkills)).toEqual([["pdf", "docx"], []]);
  expect(attachSkill(made, "write", "docx").graph.nodes.map(stepSkills)).toEqual([["pdf", "docx"], []]);

  const inside = attachSkill(flow(repeat), "write", "xlsx");
  expect(stepSkills(inside.graph.nodes[0])).toEqual(["docx", "xlsx", "pdf"]);
});

test("a debate gives the skill to every speaker", () => {
  const made = attachSkill(flow(debate), "argue", "xlsx").graph.nodes[0];
  expect(made.type === "debate" && made.participants.map((p) => p.skills)).toEqual([
    ["pdf", "xlsx"],
    ["xlsx"],
    ["pdf", "docx", "xlsx"],
  ]);
});

test("what is looked for and found is kept by step", () => {
  const looking = finding(NOT_LOOKING, { type: "looking", steps: ["write", "check"] });
  expect(looking.looking).toEqual(["write", "check"]);

  const found = finding(looking, {
    type: "found",
    steps: ["write"],
    result: {
      candidates: [skill("docx")],
      picks: [{ step: "write", id: skill("docx").id, why: "It makes Word files." }],
      problems: [],
      cost_usd: 0.004,
    },
  });
  expect(found.looking).toEqual(["check"]);
  expect(found.looked).toEqual(["write"]);
  expect(found.found).toEqual([{ step: "write", why: "It makes Word files.", skill: skill("docx") }]);
  expect(found.cost).toBeCloseTo(0.004);

  const failed = finding(found, { type: "failed", steps: ["check"], error: "no connection" });
  expect(failed.looking).toEqual([]);
  expect(failed.problems).toEqual(["no connection"]);
  expect(failed.found).toHaveLength(1);
});

test("looking again for a step forgets what was found and said for it before", () => {
  const before = {
    looking: [],
    looked: ["write", "check"],
    found: [
      { step: "write", why: "", skill: skill("docx") },
      { step: "check", why: "", skill: skill("pdf") },
    ],
    problems: ["old trouble"],
    cost: 0.01,
  };
  const again = finding(before, { type: "looking", steps: ["write"] });
  expect(again.found.map((one) => one.step)).toEqual(["check"]);
  expect(again.looked).toEqual(["check"]);
  expect(again.problems).toEqual([]);
  expect(finding(again, { type: "forget" })).toEqual(NOT_LOOKING);
});

test("a step is offered what was found for it and is not on it yet", () => {
  const search = {
    ...NOT_LOOKING,
    found: [
      { step: "write", why: "a", skill: skill("docx") },
      { step: "write", why: "b", skill: skill("pdf") },
      { step: "check", why: "c", skill: skill("lint") },
    ],
  };
  expect(suggestionsFor(search, agent("write", ["docx"])).map((one) => one.skill.name)).toEqual(["pdf"]);
  // A step with steps inside it offers theirs.
  expect(suggestionsFor(search, repeat).map((one) => one.skill.name)).toEqual(["pdf"]);
});

test("a skill that is installed is told apart from another of the same name", () => {
  const here: InstalledSkill[] = [
    { name: "docx", path: "p", origin: { repo: "someone/skills", path: "skills/docx", sha: "old" } },
    { name: "pdf", path: "q", origin: null },
  ];
  expect(alreadyHere(skill("docx"), here)).toBe("same");
  expect(alreadyHere(skill("docx", "other/skills"), here)).toBe("other");
  expect(alreadyHere(skill("pdf"), here)).toBe("other");
  expect(alreadyHere(skill("xlsx"), here)).toBeNull();
});
