import { Tooltip } from "@base-ui/react/tooltip";
import type { ProviderStatus, RunRecord } from "../api";
import type { ClaudeStatus } from "../flow/claude";
import { connectedTools } from "../flow/connected";
import { ago } from "../flow/form";
import { runLabel } from "../flow/runs";
import { ProviderArt } from "./brand";
import {
  CalendarClockDuo as CalendarClock,
  CircleHelpDuo as CircleHelp,
  FolderDuo as Folder,
  MessagesSquareDuo as NewChat,
  PanelLeftClose,
  PanelLeftOpen,
  PuzzleDuo as Puzzle,
  SettingsDuo as Settings,
  WorkflowDuo as Workflow,
} from "./icons";
import { Logo, Wordmark } from "./Logo";
import { Waves } from "./Waves";

export type View =
  | "home"
  | "canvas"
  | "skills"
  | "flows"
  | "history"
  | "schedules"
  | "settings"
  | "help";

const PLACES = [
  { view: "home", name: "New", icon: NewChat },
  { view: "canvas", name: "Playground", icon: Workflow },
  { view: "skills", name: "Skills", icon: Puzzle },
  { view: "flows", name: "Flows", icon: Folder },
  { view: "schedules", name: "Schedules", icon: CalendarClock },
  { view: "settings", name: "Settings", icon: Settings },
] as const;

/** How many runs the sidebar lists. The rest are one press away. */
export const RECENT_SHOWN = 8;

const STATUS_WORD: Record<RunRecord["status"], string> = {
  running: "running",
  succeeded: "finished",
  failed: "failed",
  cancelled: "stopped",
  paused: "paused at a limit",
};

/** The same places, in the same order, wherever you are. */
export function Rail(props: {
  view: View;
  /** Claude is waiting for an answer in the conversation. */
  waiting: boolean;
  claude: ClaudeStatus | null;
  /** The claude file picked in Settings, when there is one. */
  claudeChosen: string | null;
  /** What is set up besides Claude Code. Each one that works gets its logo next to Claude's. */
  providers?: ProviderStatus[];
  /** Only the pictures show; the words stay for screen readers and tooltips. */
  compact: boolean;
  /** Opens the menu if only the pictures show, and shortens it if not. */
  onToggle: () => void;
  onView: (view: View) => void;
  /** The latest runs, newest first, as a list to go back to, like the chats in a chat app. */
  recent?: RunRecord[];
  /** Opens one of them. */
  onRun?: (id: string) => void;
}) {
  const connected = connectedTools(props.claude, props.claudeChosen, props.providers ?? []);
  const recent = (props.recent ?? []).slice(0, RECENT_SHOWN);
  const now = Date.now();
  const foldLabel = props.compact ? "Open the menu" : "Fold the menu";

  return (
    <nav className="side" aria-label="Sections" data-compact={props.compact || undefined}>
      <div className="brand">
        <span className="brand-mark">
          <Logo width={44} />
        </span>
        <span className="brand-text">
          <Wordmark height={28} />
          <span className="brand-line">Build. Automate. Flow.</span>
        </span>
        <button
          type="button"
          className="side-fold"
          title={foldLabel}
          aria-label={foldLabel}
          aria-expanded={!props.compact}
          onClick={props.onToggle}
        >
          {props.compact ? (
            <PanelLeftOpen size={19} aria-hidden="true" />
          ) : (
            <PanelLeftClose size={19} aria-hidden="true" />
          )}
        </button>
      </div>
      {PLACES.map(({ view, name, icon: Icon }) => (
        <button
          key={view}
          type="button"
          className="side-item"
          title={name}
          aria-current={props.view === view ? "page" : undefined}
          onClick={() => props.onView(view)}
        >
          <Icon size={19} aria-hidden="true" />
          <span className="side-label">{name}</span>
          {view === "canvas" && props.waiting && (
            <span className="side-dot">
              <span className="sr-only">: waiting for you</span>
            </span>
          )}
        </button>
      ))}
      <button
        type="button"
        className="side-item"
        title="Help"
        aria-current={props.view === "help" ? "page" : undefined}
        onClick={() => props.onView("help")}
      >
        <CircleHelp size={19} aria-hidden="true" />
        <span className="side-label">Help</span>
      </button>

      {recent.length > 0 ? (
        <section className="side-recent" aria-labelledby="side-recent-title">
          <div className="side-recent-head">
            <h2 id="side-recent-title">Recent</h2>
            <button type="button" className="side-link" onClick={() => props.onView("history")}>
              See all
            </button>
          </div>
          <ul>
            {recent.map((run) => (
              <li key={run.id}>
                <button
                  type="button"
                  className="side-run"
                  title={`${runLabel(run)}, ${STATUS_WORD[run.status]}`}
                  onClick={() => props.onRun?.(run.id)}
                >
                  <span className="recent-dot" data-status={run.status} aria-hidden="true" />
                  <span className="side-run-name">{runLabel(run)}</span>
                  <span className="side-run-when">{ago(run.started, now)}</span>
                  <span className="sr-only">, {STATUS_WORD[run.status]}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ) : (
        <span className="mt-auto" />
      )}
      <Tooltip.Root>
        <Tooltip.Trigger
          delay={150}
          render={<button type="button" />}
          className="side-status"
          data-ok={connected.anyConnected}
          aria-label={connected.summary}
          onClick={() => props.onView("settings")}
        >
          <span className="conn-stack" aria-hidden="true">
            {connected.shown.map((tool) => (
              <span key={tool.id} className="conn-logo" data-state={tool.tone}>
                <ProviderArt provider={tool.id} />
              </span>
            ))}
            {connected.more > 0 && <span className="conn-more">+{connected.more}</span>}
          </span>
        </Tooltip.Trigger>
        <Tooltip.Portal>
          <Tooltip.Positioner side="right" align="end" sideOffset={10} className="layer">
            <Tooltip.Popup className="tooltip conn-tip">
              <ul className="conn-list">
                {connected.tools.map((tool) => (
                  <li key={tool.id} data-state={tool.tone}>
                    <ProviderArt provider={tool.id} />
                    <span>{tool.line}</span>
                  </li>
                ))}
              </ul>
              <span className="conn-hint">Press to open Settings</span>
            </Tooltip.Popup>
          </Tooltip.Positioner>
        </Tooltip.Portal>
      </Tooltip.Root>
      <Waves />
    </nav>
  );
}
