import { claudeNotice, type ClaudeStatus } from "../flow/claude";
import { appLetter } from "../flow/apps";
import {
  AppsDuo as AppsIcon,
  CalendarClockDuo as CalendarClock,
  CircleHelpDuo as CircleHelp,
  FolderOpenDuo as FolderOpen,
  HistoryDuo as History,
  HouseDuo as House,
  PuzzleDuo as Puzzle,
  SettingsDuo as Settings,
  WorkflowDuo as Workflow,
} from "./icons";
import { Logo } from "./Logo";
import { Waves } from "./Waves";

export type View =
  | "home"
  | "work"
  | "canvas"
  | "apps"
  | "skills"
  | "history"
  | "schedules"
  | "settings"
  | "help";

const PLACES = [
  { view: "home", name: "Home", icon: House },
  { view: "work", name: "Workspace", icon: FolderOpen },
  { view: "canvas", name: "Flow", icon: Workflow },
  { view: "apps", name: "Apps", icon: AppsIcon },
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
  /** An app was built that the person has not seen yet. */
  newApp: boolean;
  claude: ClaudeStatus | null;
  /** The claude file picked in Settings, when there is one. */
  claudeChosen: string | null;
  /** Only the pictures show; the words stay for screen readers and tooltips. */
  compact: boolean;
  onView: (view: View) => void;
  /** The apps pinned here, in order. */
  pinned: { id: string; name: string }[];
  onApp: (id: string) => void;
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
          {view === "work" && props.waiting && (
            <span className="side-dot">
              <span className="sr-only">: Claude is waiting for you</span>
            </span>
          )}
          {view === "apps" && props.newApp && (
            <span className="side-dot">
              <span className="sr-only">: a new app is ready</span>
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

      {props.pinned.length > 0 && (
        <div className="side-apps" role="group" aria-label="Pinned apps">
          {props.pinned.map((app) => (
            <button
              key={app.id}
              type="button"
              className="side-item"
              title={`Open ${app.name}`}
              onClick={() => props.onApp(app.id)}
            >
              <span className="side-tile" aria-hidden="true">
                {appLetter(app.name)}
              </span>
              <span className="side-label side-app-name">{app.name}</span>
            </button>
          ))}
        </div>
      )}

      <span className="mt-auto" />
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
