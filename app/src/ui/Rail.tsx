import { claudeNotice, type ClaudeStatus } from "../flow/claude";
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
import { Logo } from "./Logo";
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
  /** Only the pictures show; the words stay for screen readers and tooltips. */
  compact: boolean;
  /** Opens the menu if only the pictures show, and shortens it if not. */
  onToggle: () => void;
  onView: (view: View) => void;
}) {
  const notice = props.claude && claudeNotice(props.claude, props.claudeChosen);
  const status = !notice
    ? "Checking Claude Code"
    : notice.ok
      ? "Claude Code connected"
      : notice.title;

  return (
    <nav className="side" aria-label="Sections" data-compact={props.compact || undefined}>
      <div className="brand">
        <Logo />
        <span className="brand-text">
          <span className="brand-name">FlowAgent</span>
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
              <span className="sr-only">: Claude is waiting for you</span>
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
      <button
        type="button"
        className="side-status"
        data-ok={notice?.ok ?? false}
        title={status}
        onClick={() => props.onView("settings")}
      >
        <span className="side-label">{status}</span>
      </button>
      <Waves />
    </nav>
  );
}
