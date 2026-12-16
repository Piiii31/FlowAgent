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
];

export type Place = "canvas" | "skills" | "history" | "schedules" | "settings";

/** One thing a person wants to do, asked the way they would ask it. */
export interface HelpItem {
  ask: string;
  answer: string;
}

export interface Topic {
  id: "flow" | "claude" | "models" | "run" | "skills" | "share" | "money" | "wrong";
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
    id: "models",
    name: "Use other models",
    place: { view: "settings", name: "Settings" },
    items: [
      q("Can a step use a model that is not Claude?", "Yes. Pick one in the step's model list, or write its name with the provider first, such as ollama:llama3.1:8b. A name with no provider is Claude, so flows made before work as they did."),
      q("How do I use Gemini or Codex?", "Install their program, run it once in a terminal to sign in, then use a name such as gemini:gemini-2.5-pro. Settings, under Other models, says whether the program is found."),
      q("How do I use my own API key?", "Open the card of OpenAI, OpenRouter or another company on Settings, under Other models, and paste the key. It is kept in this computer's keychain and is never shown again."),
      q("How do I use a model on this computer?", "Start Ollama or LM Studio, then press Find models on its card. A model on your computer costs nothing."),
      q("Can any model do things on my computer?", "Press Test this model on its card. It asks the model to use a small tool and says how it went. Small models often only answer questions."),
      q("A model card is red.", "Its provider is not set up. Press the card, or Set up in the line over the canvas, to open Settings."),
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
      q("How do I run a flow at set times?", "Open the flow and choose Schedule, or press Run every morning under Results after a run that worked. Schedules lists what runs on its own."),
      q("How do I let a step use helper agents?", "Turn it on in the step's settings. They show under it while it runs. Press one to read its task and answer."),
    ],
  },
  {
    id: "skills",
    name: "Skills and connectors",
    place: { view: "skills", name: "Skills" },
    items: [
      q("How do I find a skill for a step?", "Choose the step and press the search button under it. Press a dashed name to read that skill before it is added."),
      q("What are the cards under a step?", "The first card is the model the step asks. Each other card is a connector it may use, such as Gmail, with what it is for and a dot that says whether it answers. A red card is not ready: press it to see why. Hide them under View."),
      q("How do I add a connector to a step?", "Press the + beside the model card under the step. A red card is not ready: press it to see why, or press Connect in the line over the canvas."),
      q("How do I know what a flow reaches outside the app?", "The line at the bottom of the canvas says what it uses, such as Gmail and Google Calendar. Claude puts a step that asks you first before anything that sends, posts or deletes."),
      q("Which model reads new skills?", "Choose it on Settings, under Folders and defaults. Automatic is the cheapest one."),
      q("Can a flow use a ready-made program from GitHub?", "Yes. When Claude plans a flow, it may offer a public program for a step, such as one that finds leads, instead of writing the work again. You read its page, its commit and each line it would run to set itself up, and tick it. Nothing is downloaded before you approve. It shows as a box-shaped card under the step."),
      q("What does adding a program do on my computer?", "It downloads that one commit into FlowAgent's own folder, then runs its setup lines one at a time, without a shell. Unusual lines need your extra tick, and some, like curl or sudo, are never run. The step does not run the program itself: FlowAgent starts it, in its own folder, without your saved keys."),
      q("A shared flow has a program I do not have. What do I do?", "Open the flow and read the Programs from GitHub part. Press Download and set up if you trust where it came from, then give it any key it reads. Until then the step's card is red and the run is blocked."),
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
      q("How do I stop a run costing too much?", "Set a spending limit on the flow. When a run gets near it you are told, and when it reaches it the run stops and asks. Nothing is lost: you can allow a little more, carry on with a cheaper model, or stop."),
      q("Can I limit what I spend in a day or a month?", "Yes. On Settings, under Spending, set the most for a day and for a month. Once one is reached, starting a run asks you first."),
      q("What will a run cost?", "The box that opens when you press Run says what the last runs of that flow cost, and how many tokens they used. A flow that never ran has no figure yet."),
      q("How do I stop one step from going on and on?", "Turn on Developer mode on Settings. A step then has fields for the most turns, the longest time and the most tool calls. A step that makes the same tool call 8 times in a row is always stopped."),
      q("Can I try a flow cheaply first?", "Yes. In the box that opens when you press Run, tick Try it small first. It runs a copy: the cheapest Claude model for every step, loops and debates cut short, and a stop at $0.25. The flow itself is not changed, and the run shows in Runs as a small try."),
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
      q("How do I find out what is not set up?", "On Home, press Check my setup. It lists Claude Code, your folder, other models, GitHub, and the connectors and programs of the open flow, and says which need you. It costs nothing."),
      q("Claude Code is not connected.", "Open Settings and look under Claude Code. It says what is wrong. If you use another model, set it up under Other models and give the steps that model."),
      q("A connector is red.", "It is not ready. Press its card to see why, or press Connect in the line over the canvas."),
      q("My Claude limit ran out in the middle of a run.", "The run stops and asks. Nothing is lost: the steps that finished and what the stopped step had done are kept. Choose to wait, to try again, or to carry on as another account or model."),
      q("How do I carry on as another Claude account?", "Add the account on Settings, under Accounts, and sign in to it. When a limit stops a step, pick it in the box that opens."),
      q("A schedule hit the limit while I was away.", "It waits as long as Settings, under Accounts, allows. Then it stops and keeps what it did. Press Continue on Runs to go on from there."),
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
