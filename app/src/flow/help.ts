// The words the app uses, for the welcome on Home, and what the help page says.
import { SHORTCUTS } from "./shortcuts";

export const WORDS: { word: string; means: string }[] = [
  {
    word: "Flow",
    means: "A route: what happens, in what order. A whole one can also be a single step in another.",
  },
  { word: "Step", means: "One job that Claude does." },
  { word: "Skill", means: "A set of instructions that makes Claude good at a job." },
  { word: "Agent", means: "A step where one Claude does what you ask." },
  { word: "Split", means: "A step that sends work down several branches." },
  { word: "Debate", means: "A step where models argue until they agree." },
  { word: "Combine", means: "A step that joins branches into one answer." },
  { word: "Repeat", means: "A step that does other steps again until a goal is met." },
  { word: "Pause for me", means: "A step that stops the run until you approve." },
  { word: "Model", means: "Which Claude does a step. Haiku is the cheapest, Opus the most capable." },
  { word: "Spending limit", means: "A run stops when it has cost this much." },
  {
    word: "App",
    means: "A small tool of your own that Claude builds. It runs in its own window and cannot reach FlowAgent or your files.",
  },
];

export type Place = "canvas" | "apps" | "skills" | "history" | "schedules" | "settings";

/** One thing a person wants to do, asked the way they would ask it. */
export interface HelpItem {
  ask: string;
  answer: string;
}

export interface Topic {
  id: "flow" | "claude" | "run" | "apps" | "skills" | "share" | "money" | "wrong";
  name: string;
  items: HelpItem[];
  /** Where these things are done, when it is one place. */
  place?: { view: Place; name: string };
}

const q = (ask: string, answer: string): HelpItem => ({ ask, answer });

export const TOPICS: Topic[] = [
  {
    id: "flow",
    name: "Build a flow",
    place: { view: "canvas", name: "Flow" },
    items: [
      q("How do I start from a sentence?", "On an empty canvas, say what it should do, pick the connectors it may use, and press Build it with Claude."),
      q("How do I add the next step?", "Press the + on the right of a step."),
      q("How do I join two steps?", "Drag from a + onto another step."),
      q("How do I put a step into a line, or cut the line?", "Point at the line and press + or ×."),
      q("How do I select several steps?", "Press Ctrl+A, or Ctrl+click them, or hold Shift and drag a box over them. Then drag one to move them all, or press Delete."),
      q("How do I draw a box without Shift?", "Press the Select button, then drag. Move the view with the middle or right mouse button."),
      q("How do I join several answers into one?", "Select the steps, then press Merge."),
      q("How do I bring in another flow?", "Press File, then Add a flow to this one."),
      q("How do I use a whole flow as one step?", "Press Advanced, then Flow. Or File, then Add a flow as one step."),
      q("How do I see the steps inside a card?", "Double-click it, and use the names above the canvas to go back."),
      q("How do I keep a flow to use again?", "Press the star beside its name. It waits on Home and under Templates."),
      q("How do I get more room?", "Use the buttons at the two ends of the toolbar to hide the lists. Drag the left edge of the right panel to size it, and double-click the edge for the usual width."),
    ],
  },
  {
    id: "claude",
    name: "Get help from Claude",
    place: { view: "canvas", name: "Flow" },
    items: [
      q("How do I change the open flow with words?", "Say what to change on the Agent tab at the right. Nothing applies until you press Apply changes."),
      q("How do I give Claude a file or a command?", "In its box, type @ for a file of the working folder, or / for commands and skills."),
      q("How do I choose how much Claude asks me?", "Use the mode button under the box, or press Shift+Tab in the box."),
      q("How do I speak instead of typing?", "On Windows, press the microphone beside Send, or Win+H. Windows turns your speech into text."),
      q("Can I follow the conversation on my phone?", "Press the Remote Control button above it. It needs a claude.ai account."),
    ],
  },
  {
    id: "run",
    name: "Run and read results",
    place: { view: "history", name: "Runs" },
    items: [
      q("How do I run a flow?", "Press Run, or Ctrl+Enter. The answers show under Results, and every run is kept under Runs."),
      q("How do I see what a step was asked?", "Under Logs, press a line about the step, then open What it was given."),
      q("How do I name, note or delete past runs?", "On Runs, open a run to name it, or tick several and press Delete."),
      q("How do I run a flow at set times?", "Open the flow and choose Schedule. Schedules lists what runs on its own."),
      q("How do I let a step use helper agents?", "Turn it on in the step's settings. They show under it while it runs. Press one to read its task and answer."),
    ],
  },
  {
    id: "apps",
    name: "Apps",
    place: { view: "apps", name: "Apps" },
    items: [
      q("How do I make an app?", "Under Apps, press Build an app and say what you need. It is checked and tried before you get it."),
      q("How do I change an app?", "Press Change on its card. What you saved in it stays, and Go back brings the version before."),
      q("How do I give every app my own rules?", "On Settings, under Instructions for apps."),
      q("How do I keep an app at hand?", "Press Pin to side bar on its card."),
      q("How do I send an app to someone?", "Press Share. What you saved in it stays out unless you tick Include my data."),
      q("How do I add an app I was sent?", "Press Add from a file, or drop the .flowapp file on the window. You read what it holds first."),
      q("How do I use an app in a flow?", "Press the + under a step. It only reads until you turn on May change data. Undo changes to it on a run puts its data back."),
      q("How do I run a flow from a button in an app?", "Press Choose flow on its card, then the button in the app. You see what would run and say yes each time."),
      q("Can an app use the internet?", "It asks when you open it. Allow internet and Turn internet off on its card change your answer."),
    ],
  },
  {
    id: "skills",
    name: "Skills and connectors",
    place: { view: "skills", name: "Skills" },
    items: [
      q("How do I find a skill for a step?", "Choose the step and press the search button under it. Press a dashed name to read that skill before it is added."),
      q("How do I add a connector to a step?", "Press the + under the step. A red one is not ready: press it to see why."),
      q("Which model reads new skills?", "Choose it on Settings, under Folders and defaults. Automatic is the cheapest one."),
    ],
  },
  {
    id: "share",
    name: "Share flows",
    items: [
      q("How do I open a flow someone sent me?", "Drop its .md file on the window. You read what it does before anything opens."),
      q("How do I publish a flow to GitHub?", "Press the GitHub button at the top. It asks you to connect first, once, in Settings."),
    ],
  },
  {
    id: "money",
    name: "Keep the cost low",
    place: { view: "settings", name: "Settings" },
    items: [
      q("How do I stop a run costing too much?", "Set a spending limit on the flow. A run stops when it has cost that much."),
      q("Which model should I pick?", "Haiku is the cheapest and Opus the most capable. Each step can have its own."),
      q("How do I use fewer tokens?", "Turn on Token saver on Settings, under Claude Code. It says what it runs before it does."),
    ],
  },
  {
    id: "wrong",
    name: "When something goes wrong",
    place: { view: "settings", name: "Settings" },
    items: [
      q("A step failed. Do I pay for everything again?", "No. Press Run again from on Results or on Runs. Finished steps that have not changed are kept, not paid for again."),
      q("Claude Code is not connected.", "Open Settings and look under Claude Code. It says what is wrong."),
      q("A connector is red.", "It is not ready. Press it to see why."),
    ],
  },
];

/** Every key that does something, those of the shortcuts first. */
export const KEYS: { does: string; keys: string[] }[] = [
  ...SHORTCUTS.map(({ does, keys }) => ({ does, keys })),
  { does: "Move to the next button, field or step", keys: ["Tab"] },
  { does: "Choose the step you have moved to", keys: ["Enter"] },
  { does: "Move the chosen step", keys: ["Arrow keys"] },
  { does: "Remove the chosen step", keys: ["Delete"] },
  { does: "Close what is open", keys: ["Esc"] },
];

/** What of the help holds every word that was typed. */
export function findHelp(query: string) {
  const typed = query.toLowerCase().split(/\s+/).filter(Boolean);
  const has = (...texts: string[]) => {
    const text = texts.join(" ").toLowerCase();
    return typed.every((word) => text.includes(word));
  };
  if (!typed.length) return { topics: TOPICS, words: WORDS, keys: KEYS };
  return {
    topics: TOPICS.map((topic) => ({
      ...topic,
      items: topic.items.filter((item) => has(item.ask, item.answer)),
    })).filter((topic) => topic.items.length > 0),
    words: WORDS.filter(({ word, means }) => has(word, means)),
    keys: KEYS.filter(({ does, keys }) => has(does, ...keys)),
  };
}
