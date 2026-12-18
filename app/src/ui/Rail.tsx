import { Tooltip } from "@base-ui/react/tooltip";
import type { ProviderStatus } from "../api";
import type { ClaudeStatus } from "../flow/claude";
import { connectedTools } from "../flow/connected";
import { ProviderArt } from "./brand";
import {
  CalendarClockDuo as CalendarClock,
  CircleHelpDuo as CircleHelp,
  HistoryDuo as History,
  HouseDuo as House,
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
  | "history"
  | "schedules"
  | "settings"
  | "help";

const PLACES = [
  { view: "home", name: "Home", icon: House },
  { view: "canvas", name: "Flow", icon: Workflow },
  { view: "skills", name: "Skills", icon: Puzzle },
  { view: "history", name: "Runs", icon: History },
  { view: "schedules", name: "Schedules", icon: CalendarClock },
  { view: "settings", name: "Settings", icon: Settings },
] as const;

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
}) {
  const connected = connectedTools(props.claude, props.claudeChosen, props.providers ?? []);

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

      <span className="mt-auto" />
      <button
        type="button"
        className="side-item side-fold"
        title={props.compact ? "Open the menu" : "Fold the menu"}
        aria-expanded={!props.compact}
        onClick={props.onToggle}
      >
        {props.compact ? (
          <PanelLeftOpen size={19} aria-hidden="true" />
        ) : (
          <PanelLeftClose size={19} aria-hidden="true" />
        )}
        <span className="side-label">{props.compact ? "Open the menu" : "Fold the menu"}</span>
      </button>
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
