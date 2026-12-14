// Every call into Rust, in one place.

import { invoke as tauri, type InvokeArgs } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { SkillNeed } from "./flow/agent";
import type { ChatMode, ChatUpdate } from "./flow/chat";
import type { ClaudeStatus } from "./flow/claude";
import type { Update } from "./flow/runState";
import type { FlowApp } from "./flow/appUse";
import { readable } from "./flow/form";
import type { Settings } from "./flow/settings";
import type { Flow, InputKind, McpServer, SkillRef } from "./flow/types";

export interface Description {
  name: string;
  description: string;
  nodes: { id: string; depth: number; detail: string }[];
  skills: { name: string; installed: boolean; source: SkillRef | null }[];
  mcp: { name: string; config: string }[];
  /** The person's own apps the steps use. */
  apps: { connector: string; app: string; steps: string[]; changing: string[] }[];
  env_vars: string[];
  permissions: string[];
  budget_usd: number | null;
  inputs: {
    name: string;
    label: string;
    kind: InputKind;
    required: boolean;
    default: string | null;
  }[];
  checkpoints: string[];
  /** Steps in auto mode, where Claude picks its own tools. */
  auto: string[];
  /** Steps that use the person's own browser. */
  browser: string[];
}

/** What the person chose for Claude while it plans. */
export interface CreateOptions {
  model: string;
  effort: string;
  chrome: boolean;
  folder: boolean;
  web: boolean;
  userSettings: boolean;
}

/** A skill that could be installed, at one exact commit. */
export interface Candidate {
  id: string;
  repo: string;
  sha: string;
  path: string;
  name: string;
  about: string;
  stars: number;
  official: boolean;
  files: string[];
  risky: string[];
  notes: string[];
  /** What the model that read it says to know first. */
  warnings: string[];
  instructions: string;
}

export interface Pick {
  step: string;
  id: string;
  why: string;
}

/** What a search for the skills of some steps gave. */
export interface StepSkills {
  candidates: Candidate[];
  picks: Pick[];
  /** What could not be searched or read, or found nothing. */
  problems: string[];
  cost_usd: number;
}

export interface PlanView {
  summary: string;
  flow: Flow;
  description: Description;
  skills: Candidate[];
  picks: Pick[];
  problems: string[];
  cost_usd: number;
}

export interface RunRequest {
  flow: Flow;
  folder: string;
  inputs: Record<string, string>;
  autoApprove: boolean;
  userSettings: boolean;
  /** The file the flow was opened from or saved to. */
  source?: string | null;
  /** An earlier run whose finished steps are kept where they have not changed. */
  resume?: string | null;
}

export type When =
  | { every: "hours"; hours: number }
  | { every: "day"; hour: number; minute: number }
  | { every: "week"; day: number; hour: number; minute: number };

export interface Schedule {
  id: string;
  flow: string;
  when_text: string;
  workdir: string;
  inputs: Record<string, string>;
  auto_approve: boolean;
}

export interface RunRecord {
  id: string;
  flow: string;
  started: number;
  finished: number | null;
  status: "running" | "succeeded" | "failed" | "cancelled";
  trigger: "manual" | "scheduled";
  workdir: string;
  inputs: Record<string, string>;
  cost_usd: number;
  input_tokens: number;
  output_tokens: number;
  error: string | null;
  nodes: {
    id: string;
    status: "running" | "done" | "failed" | "skipped";
    runs: number;
    output: string;
    /** Left out when the step asked Claude nothing. */
    given?: string;
    error: string | null;
    warnings: string[];
    cost_usd: number;
    /** Left out when it started none. `ok` is null if the run ended first. */
    helpers?: { id: string; name: string; task: string; ok: boolean | null; answer: string }[];
    /** Its result was taken from an earlier run. */
    kept?: boolean;
    /** Set on a finished step a later run can keep. */
    fingerprint?: string;
  }[];
  source: string | null;
  /** The flow as it ran. Missing in the list, and in runs kept before it was. */
  text?: string;
  user_settings?: boolean;
  /** A name and a note the person gave the run. */
  title?: string | null;
  note?: string | null;
}

export interface RepoHit {
  full_name: string;
  description: string;
  stars: number;
  forks: number;
  pushed: string;
  archived: boolean;
}

export interface Listing {
  repo: string;
  sha: string;
  skills: { name: string; path: string; files: number }[];
}

export interface Review {
  repo: string;
  sha: string;
  skills: {
    name: string;
    path: string;
    files: string[];
    risky: string[];
    notes: string[];
    instructions: string;
  }[];
}

export interface InstalledSkill {
  name: string;
  path: string;
  origin: { repo: string; path: string; sha: string } | null;
}

/** Work that was not saved when the app last closed. */
export interface Recovery {
  flow: Flow;
  path: string | null;
  /** Seconds since 1970. */
  saved_at: number;
}

/** A flow that comes with the app. */
export interface Example {
  id: string;
  flow: Flow;
}

/** A flow ready to leave the app. */
export interface Shared {
  flow: Flow;
  text: string;
  /** Skills that whoever receives the file cannot install from it. */
  unknown_skills: string[];
}

/** A message to Claude about the working folder. */
export interface ChatMessage {
  text: string;
  folder: string;
  model: string | null;
  effort: string | null;
  mode: ChatMode;
  userSettings: boolean;
  browser: boolean;
  /** Forget the conversation and begin another. */
  restart: boolean;
  /** The flow open on the canvas, so that Claude can talk about and change it. */
  flow?: Flow | null;
  /** The step chosen there. */
  step?: string | null;
  /** The conversation the window shows. `spent` is what it has cost so far. */
  resume?: { id: string; spent: number } | null;
}

export interface Secret {
  name: string;
  value: string;
}

/** A connector read from pasted text, with the keys it held. */
export interface Pasted {
  name: string;
  config: unknown;
  secrets: Secret[];
}

/** A connector Claude Code already has. Its keys' values stay in Rust. */
export interface KnownConnector {
  name: string;
  config: unknown;
  copied: string[];
}

/** A connector as the dialog holds it, to be tried or added. */
export interface ConnectorDraft {
  name: string;
  config: unknown;
  secrets: Secret[];
  /** The server of Claude Code's it was copied from. */
  fromClaude: string | null;
}

/** A file or folder inside the working folder. */
export interface Entry {
  name: string;
  dir: boolean;
  size: number;
}

export interface Preview {
  /** `null` when the file is not text. */
  text: string | null;
  truncated: boolean;
  size: number;
}

/** Every refusal from Rust arrives worded for the screen. */
const invoke = <T>(command: string, args?: InvokeArgs): Promise<T> =>
  tauri<T>(command, args).catch((error) => Promise.reject(readable(String(error))));

/** Whether there is a GitHub token. The window never gets the token itself. */
export interface TokenState {
  stored: boolean;
  environment: boolean;
}

/** A flow the person starred. It is kept inside the app. */
export interface Favorite {
  id: string;
  name: string;
  description: string;
  steps: number;
  /** Seconds since 1970. */
  saved: number;
}

/** Whose token it is. `can_publish` is `null` when GitHub does not say. */
export interface GithubAccount {
  login: string;
  can_publish: boolean | null;
}

/** A Gist that was made. */
export interface Published {
  url: string;
  id: string;
  public: boolean;
}

/** What Settings offers for reading skills. */
export interface ReadingChoices {
  /** The name of the model used when nothing is chosen. */
  automatic: string;
  models: { value: string; name: string }[];
}

/** A button an app lists, and the flow picked for it on this computer. */
export interface AppButton {
  name: string;
  about: string;
  flow: string | null;
  flowName: string | null;
}

/** An app asks to run the flow of one of its buttons. */
export interface Pressed {
  app: string;
  /** Which press it is, to answer it by. */
  ask: number;
  button: string;
  text: string;
}

/** What a press would do, shown before the yes. */
export interface Press {
  appName: string;
  flowName: string;
  budgetUsd: number;
  /** The flow had no limit of its own. */
  givenLimit: boolean;
  sends: string | null;
  reaches: string[];
  /** The tools its steps may use. */
  permissions: string[];
  /** Steps where Claude picks its own tools, and steps in your browser. */
  auto: string[];
  browser: string[];
  apps: FlowApp[];
}

export interface PressDone {
  app: string;
  ask: number;
  error: string | null;
  /** Whether the app was still open to take the answer. */
  delivered: boolean;
}

/** One of the person's own small apps. */
export interface AppInfo {
  id: string;
  name: string;
  description: string;
  version: number;
  /** The web sites it wants to reach. */
  sites: string[];
  /** Those of them you let it reach, on this computer. */
  allowedSites: string[];
  /** Buttons in it that ask to run one of your flows. */
  buttons: AppButton[];
  /** Whether it has kept anything yet. */
  hasData: boolean;
  /** Seconds since 1970. */
  changed: number;
  /** The version "Go back" would return to. */
  previous: number | null;
  /** Whether it, or a change to it, came from someone else. */
  received: boolean;
}

/** What an app file holds, shown before anything is done with it. */
export interface Offer {
  /** Names the offer when it is accepted or turned down. */
  token: string;
  name: string;
  description: string;
  version: number;
  files: string[];
  sites: string[];
  hasData: boolean;
  /** How large the file is. */
  bytes: number;
  /** How it stands to the person's own copy. */
  relation: "new" | "same" | "update" | "older" | "diverged";
  /** Whether Claude can put both sets of changes together. */
  canCombine: boolean;
  yours: { id: string; name: string; version: number } | null;
  added: string[];
  removed: string[];
  changed: string[];
}

/** What is asked of Claude for one app. */
export interface BuildRequest {
  /** The app to change, or `null` for a new one. */
  id: string | null;
  message: string;
  model: string;
  effort: string;
  /** The most it may cost, fixes included. */
  budgetUsd: number;
  /** Installed skills to follow. */
  skills: string[];
  folder: string;
  userSettings: boolean;
  /** The offer to combine with the app being changed. */
  combine: string | null;
}

export interface Built {
  id: string;
  name: string;
  version: number;
  costUsd: number;
  /** What Claude says the app does, or what changed. */
  summary: string;
  /** Files it did not have before, told when its code came from someone else. */
  newFiles: string[];
  /** Sites it did not ask for before. */
  newSites: string[];
  /** Actions for flows it did not offer before, told like the new files. */
  newActions: string[];
}

export const api = {
  appsList: () => invoke<AppInfo[]>("apps_list"),
  flowApps: (flow: Flow, userSettings: boolean) =>
    invoke<FlowApp[]>("flow_apps", { flow, userSettings }),
  appAllow: (flow: Flow, apps: string[]) => invoke<void>("app_allow", { flow, apps }),
  /** The apps whose data a run changed and can put back. */
  appChanges: (run: string) => invoke<AppInfo[]>("app_changes", { run }),
  appUndo: (run: string, id: string) => invoke<void>("app_undo", { run, id }),
  appOpen: (id: string) => invoke<void>("app_open", { id }),
  /** Says yes to the sites an app lists, or takes the yes back. */
  appSites: (id: string, allow: boolean) => invoke<void>("app_sites", { id, allow }),
  appButtonChoose: (id: string, button: string, flow: string | null) =>
    invoke<void>("app_button_choose", { id, button, flow }),
  appButtonPlan: (id: string, ask: number, button: string, text: string) =>
    invoke<Press>("app_button_plan", { id, ask, button, text }),
  /** Gives the run's number. The answer goes to the app when it ends. */
  appButtonRun: (id: string, ask: number, folder: string) =>
    invoke<string>("app_button_run", { id, ask, folder }),
  appButtonDecline: (id: string, ask: number, why: string | null) =>
    invoke<void>("app_button_decline", { id, ask, why }),
  onAppButton: (handle: (pressed: Pressed) => void) =>
    listen<Pressed>("app-button", (event) => handle(event.payload)),
  onAppButtonDone: (handle: (done: PressDone) => void) =>
    listen<PressDone>("app-button-done", (event) => handle(event.payload)),
  /** The window that pressed a button has been closed. */
  onAppButtonGone: (handle: (gone: { app: string; ask: number }) => void) =>
    listen<{ app: string; ask: number }>("app-button-gone", (event) => handle(event.payload)),
  appDelete: (id: string) => invoke<void>("app_delete", { id }),
  /** Claude makes or changes an app. Takes minutes; progress arrives as events. */
  appBuild: (request: BuildRequest) => invoke<Built>("app_build", { request }),
  appBuildStop: () => invoke<boolean>("app_build_stop"),
  appGoBack: (id: string) => invoke<number>("app_go_back", { id }),
  /** Asks where to save the app, and writes it there. `null` when cancelled. */
  appShare: (id: string, includeData: boolean) =>
    invoke<string | null>("app_share", { id, includeData }),
  pickAppFile: () => open({ multiple: false, filters: [{ name: "FlowAgent app", extensions: ["flowapp"] }] }),
  appReceive: (path: string) => invoke<Offer>("app_receive", { path }),
  appReceiveAccept: (token: string, choice: "add" | "replace") =>
    invoke<string>("app_receive_accept", { token, choice }),
  appReceiveDiscard: (token: string) => invoke<void>("app_receive_discard", { token }),
  onBuildProgress: (handle: (line: string) => void) =>
    listen<string>("app-build", (event) => handle(event.payload)),
  defaultFolder: () => invoke<string>("default_folder"),
  /** Opens Windows voice typing, which writes into the box that has the cursor. */
  voiceTyping: () => invoke<void>("voice_typing"),
  claudeCheck: () => invoke<ClaudeStatus>("claude_check"),
  /** Asks Claude Code what it offers. No model is called. */
  readingModels: () => invoke<ReadingChoices>("reading_models"),
  /** Whether the token saver is downloaded and can run. */
  saverReady: () => invoke<boolean>("saver_ready"),
  /** Finds Python and downloads the token saver, once. */
  saverPrepare: () => invoke<void>("saver_prepare"),
  /** Deletes the token saver and what it learned. */
  saverRemove: () => invoke<void>("saver_remove"),
  findStepSkills: (flow: Flow, folder: string, needs: SkillNeed[], userSettings: boolean) =>
    invoke<StepSkills>("find_step_skills", { flow, folder, needs, userSettings }),
  examples: () => invoke<Example[]>("examples"),
  recoveryLoad: () => invoke<Recovery | null>("recovery_load"),
  recoverySave: (flow: Flow, path: string | null) => invoke<void>("recovery_save", { flow, path }),
  recoveryClear: () => invoke<void>("recovery_clear"),
  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSave: (settings: Settings) => invoke<void>("settings_save", { settings }),
  openFlow: (path: string) => invoke<Flow>("open_flow", { path }),
  parseFlow: (text: string) => invoke<Flow>("parse_flow", { text }),
  flowMarkdown: (flow: Flow, folder: string) =>
    invoke<Shared>("flow_markdown", { flow, folder }),
  saveFlow: (path: string, flow: Flow, folder: string) =>
    invoke<Shared>("save_flow", { path, flow, folder }),
  checkFlow: (flow: Flow, folder: string) =>
    invoke<string[]>("check_flow", { flow, folder }).then((found) => found.map(readable)),
  describeFlow: (flow: Flow, folder: string) =>
    invoke<Description>("describe_flow", { flow, folder }),

  startRun: (request: RunRequest) => invoke<string>("start_run", { request }),
  answerCheckpoint: (run: string, node: string, answer: string | null) =>
    invoke<boolean>("answer_checkpoint", { run, node, answer }),
  stopRun: (run: string) => invoke<boolean>("stop_run", { run }),
  onRunUpdate: (handle: (update: Update) => void) =>
    listen<Update>("run", (event) => handle(event.payload)),

  historyList: () => invoke<RunRecord[]>("history_list"),
  historyLoad: (id: string) => invoke<RunRecord>("history_load", { id }),
  historyClear: () => invoke<void>("history_clear"),
  historyDelete: (ids: string[]) => invoke<number>("history_delete", { ids }),
  historyEdit: (id: string, title: string | null, note: string | null) =>
    invoke<RunRecord>("history_edit", { id, title, note }),
  openDataFolder: () => invoke<void>("open_data_folder"),
  /** Asks where to put an answer, writes it there and says where, or nothing. */
  saveAnswer: (name: string, text: string) =>
    invoke<string | null>("save_answer", { name, text }),

  scheduleList: () => invoke<Schedule[]>("schedule_list"),
  scheduleAdd: (request: RunRequest & { when: When }) =>
    invoke<Schedule>("schedule_add", { request }),
  scheduleRemove: (id: string) => invoke<void>("schedule_remove", { id }),

  favoritesList: () => invoke<Favorite[]>("favorites_list"),
  favoriteAdd: (flow: Flow, folder: string) => invoke<Favorite>("favorite_add", { flow, folder }),
  favoriteOpen: (id: string) => invoke<Flow>("favorite_open", { id }),
  favoriteRemove: (id: string) => invoke<void>("favorite_remove", { id }),

  githubToken: () => invoke<TokenState>("github_token_state"),
  saveGithubToken: (token: string | null) => invoke<void>("save_github_token", { token }),
  githubAccount: () => invoke<GithubAccount | null>("github_account"),
  publishFlow: (flow: Flow, folder: string, isPublic: boolean) =>
    invoke<Published>("github_publish", { flow, folder, public: isPublic }),
  openTokenPage: () => invoke<void>("open_token_page"),
  openGithubLink: (url: string) => invoke<void>("open_github_link", { url }),
  searchSkills: (query: string) =>
    invoke<{ repos: RepoHit[]; official: string[] }>("search_skills", { query }),
  repoSkills: (repo: string) => invoke<Listing>("repo_skills", { repo }),
  reviewSkills: (repo: string, gitRef: string | null, paths: string[]) =>
    invoke<Review>("review_skills", { repo, gitRef, paths }),
  installSkills: (
    repo: string,
    sha: string,
    paths: string[],
    project: string | null,
    allowRisky: boolean,
  ) => invoke<string[]>("install_skills", { repo, sha, paths, project, allowRisky }),
  installedSkills: (project: string | null) =>
    invoke<InstalledSkill[]>("installed_skills", { project }),
  removeSkill: (name: string, project: string | null) =>
    invoke<void>("remove_skill", { name, project }),
  skillChoices: (folder: string) =>
    invoke<{ name: string; about: string }[]>("skill_choices", { folder }),

  createPropose: (request: {
    message: string;
    restart: boolean;
    options: CreateOptions;
    folder: string;
    /** Chosen for the flow. Claude is told their names only. */
    connectors: McpServer[];
  }) => invoke<PlanView>("create_propose", { request }),
  createCancel: () => invoke<boolean>("create_cancel"),
  /** The window names skills by id only; Rust knows where they come from. */
  createApprove: (picks: { step: string; id: string }[], allowRisky: boolean) =>
    invoke<{ flow: Flow; notes: string[] }>("create_approve", { picks, allowRisky }),
  onCreateProgress: (handle: (line: string) => void) =>
    listen<string>("create", (event) => handle(event.payload)),

  connectorRead: (text: string) => invoke<Pasted[]>("connector_read", { text }),
  connectorsOfClaude: (folder: string) =>
    invoke<KnownConnector[]>("connectors_of_claude", { folder }),
  connectorKeep: (draft: ConnectorDraft, folder: string) =>
    invoke<void>("connector_keep", { draft, folder }),
  /** Says what Claude Code reports: `connected`, `failed` and so on. */
  connectorTest: (draft: ConnectorDraft, folder: string) =>
    invoke<string>("connector_test", { draft, folder }),
  /** Whether a connector of the flow would answer. `approve` starts one that
   *  has not been approved yet. */
  connectorStatus: (name: string, config: unknown, folder: string, approve: boolean) =>
    invoke<{ status: string; missing: string[] }>("connector_status", {
      name,
      config,
      folder,
      approve,
    }),

  pickFlowFile: () =>
    open({ multiple: false, filters: [{ name: "Flow", extensions: ["md", "markdown"] }] }),
  pickSaveFile: (name: string) =>
    save({ defaultPath: `${name}.md`, filters: [{ name: "Flow", extensions: ["md"] }] }),
  /** Returns when the turn is over; what happens meanwhile arrives as events. */
  chatSend: (message: ChatMessage) => invoke<void>("chat_send", { message }),
  chatAnswer: (id: string, allow: boolean, always: boolean) =>
    invoke<boolean>("chat_answer", { id, allow, always }),
  chatStop: () => invoke<boolean>("chat_stop"),
  /** Returns when Remote Control is off again. */
  chatRemoteOn: (message: ChatMessage) => invoke<void>("chat_remote_on", { message }),
  chatRemoteOff: () => invoke<boolean>("chat_remote_off"),
  /** The flow in a file Claude wrote, if it may replace the open one. */
  flowFromAnswer: (file: string, base: Flow, folder: string, browser: boolean) =>
    invoke<Flow>("flow_from_answer", { file, base, folder, browser }),
  openClaudeLink: (url: string) => invoke<void>("open_claude_link", { url }),
  pickFile: (from: string) => open({ multiple: false, defaultPath: from }),
  onChatUpdate: (handle: (update: ChatUpdate) => void) =>
    listen<ChatUpdate>("chat", (event) => handle(event.payload)),
  folderList: (folder: string, path: string) =>
    invoke<Entry[]>("folder_list", { folder, path }),
  folderRead: (folder: string, path: string) =>
    invoke<Preview>("folder_read", { folder, path }),
  folderNew: (parent: string, name: string) => invoke<string>("folder_new", { parent, name }),
  folderReveal: (folder: string, path: string) =>
    invoke<void>("folder_reveal", { folder, path }),
  pickFolder: (from: string) => open({ directory: true, defaultPath: from }),
  pickProgram: () => open({ multiple: false, title: "Where is claude?" }),
};
