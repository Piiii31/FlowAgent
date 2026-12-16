// What a new person has to do before FlowAgent is useful, as a short list.

import type { ClaudeStatus } from "./claude";

export type SetupId = "claude" | "folder" | "run" | "github";

export interface SetupInput {
  /** `null` while Claude Code is being checked. */
  claude: ClaudeStatus | null;
  /** Whether a model from another provider (Gemini, Codex, a key, a local one) is ready. */
  otherModel?: boolean;
  /** Whether a working folder was chosen, rather than the one made for them. */
  folderChosen: boolean;
  /** Whether there is a GitHub token. `null` until it is known. */
  github: boolean | null;
  /** Whether any flow has been run. */
  ran: boolean;
}

export interface SetupStep {
  id: SetupId;
  done: boolean;
  /** Not needed to use the app. */
  optional: boolean;
  title: string;
  about: string;
  /** The button's words, or nothing when there is nothing to press. */
  action: string;
}

const WHERE = "Or set up another model in Settings, under Other models.";

function claudeStep(claude: SetupInput["claude"], otherModel = false): SetupStep {
  const step = (done: boolean, title: string, about: string, action = ""): SetupStep => ({
    id: "claude",
    done,
    optional: false,
    title,
    about,
    action,
  });
  if (!claude) return step(false, "Checking Claude Code…", "It does the work in every step.");
  if (claude.state === "ready") {
    return step(true, "Claude Code is ready", `Version ${claude.version}, signed in.`);
  }
  // Another model can do the work, so a new person is not stuck.
  if (otherModel) {
    return step(
      true,
      "Another model is set up",
      "Claude Code is not set up. The examples use Claude Code, so give their steps your other model.",
    );
  }
  switch (claude.state) {
    case "signedOut":
      return step(false, "Sign in to Claude Code", `Run claude auth login in a terminal. ${WHERE}`, "Open Settings");
    case "notFound":
      return step(false, "Install Claude Code", `It does the work in every step. ${WHERE}`, "Open Settings");
    case "broken":
      return step(false, "Claude Code did not answer", `Update it, or choose another file. ${WHERE}`, "Open Settings");
  }
}

export function setupSteps(input: SetupInput): SetupStep[] {
  return [
    claudeStep(input.claude, input.otherModel),
    {
      id: "folder",
      done: input.folderChosen,
      optional: false,
      title: input.folderChosen ? "Working folder chosen" : "Choose a working folder",
      about: "Steps read and write files there.",
      action: input.folderChosen ? "" : "Choose a folder",
    },
    {
      id: "run",
      done: input.ran,
      optional: false,
      title: input.ran ? "You have run a flow" : "Run your first flow",
      about: "Open the example, then press Run.",
      action: input.ran ? "" : "Try an example",
    },
    {
      id: "github",
      done: input.github === true,
      optional: true,
      title: input.github === true ? "GitHub connected" : "Connect GitHub",
      about: "Publish flows as a link, and find skills without waiting. Optional.",
      action: input.github === true ? "" : "Connect",
    },
  ];
}

/** How far along, and whether everything that is needed is done. */
export function setupProgress(steps: SetupStep[]) {
  return {
    done: steps.filter((step) => step.done).length,
    total: steps.length,
    finished: steps.every((step) => step.done || step.optional),
  };
}

/** What to say at the top of Home, for the hour (0 to 23). */
export function greeting(hour: number): string {
  if (hour >= 5 && hour < 12) return "Good morning";
  if (hour >= 12 && hour < 18) return "Good afternoon";
  if (hour >= 18 && hour < 23) return "Good evening";
  return "Good night";
}
