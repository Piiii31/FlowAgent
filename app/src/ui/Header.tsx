import { useEffect, useState } from "react";
import { savedLabel } from "../flow/form";
import { ChevronDown, CircleCheck, CircleHelp, Folder, Moon, Play, Share2, Star, Sun, Workflow } from "./icons";
import { IconButton } from "./kit/IconButton";
import { Menu, type MenuEntry } from "./kit/Menu";

interface Props {
  name: string;
  onRename: (name: string) => void;
  /** Whether there are changes that are not on disk. */
  dirty: boolean;
  /** The file it is in, if it is in one. */
  path: string | null;
  /** When it was saved here, in milliseconds. */
  savedAt: number | null;
  folder: string;
  onPickFolder: () => void;
  dark: boolean;
  onToggleTheme: () => void;
  file: (MenuEntry | null)[];
  share: MenuEntry[];
  canShare: boolean;
  canRun: boolean;
  onRun: () => void;
  /** Points a new person at Run. */
  hint: boolean;
  /** Whether the flow is one of the favorites, and what the star does. */
  starred: boolean;
  onStar: () => void;
  /** Opens the short guide to this screen. */
  onHelp: () => void;
}

/** "Saved 2m ago" has to move on by itself. */
function useNow(every: number) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), every);
    return () => clearInterval(timer);
  }, [every]);
  return now;
}

/** What is open, whether it is safe, and what to do with it. */
export function Header(props: Props) {
  const now = useNow(30_000);
  const saved = savedLabel(props, now);

  return (
    <header className="bar">
      <div className="flow-chip">
        <Workflow size={18} aria-hidden="true" />
        <input
          className="flow-name"
          aria-label="Name of the flow"
          size={Math.max(8, props.name.length)}
          value={props.name}
          onChange={(e) => props.onRename(e.target.value)}
        />
        <Menu
          trigger={
            <button type="button" className="btn btn-quiet btn-small">
              File <ChevronDown size={16} aria-hidden="true" />
            </button>
          }
          entries={props.file}
        />
        <IconButton
          label={props.starred ? "Take it out of your favorites" : "Add it to your favorites"}
          className="star"
          data-on={props.starred || undefined}
          icon={<Star size={17} aria-hidden="true" />}
          onClick={props.onStar}
        />
      </div>
      <span className="saved" role="status">
        {saved && !props.dirty && <CircleCheck size={15} aria-hidden="true" />}
        {saved}
      </span>
      <span className="grow" />
      <IconButton
        label="How this screen works"
        icon={<CircleHelp size={18} aria-hidden="true" />}
        onClick={props.onHelp}
      />
      <IconButton
        label={props.dark ? "Use the light theme" : "Use the dark theme"}
        icon={
          props.dark ? <Moon size={18} aria-hidden="true" /> : <Sun size={18} aria-hidden="true" />
        }
        onClick={props.onToggleTheme}
      />
      <button
        type="button"
        className="btn folder"
        title={`Steps work in ${props.folder}. Click to choose another folder.`}
        onClick={props.onPickFolder}
      >
        <Folder size={16} className="shrink-0" aria-hidden="true" />
        <span className="folder-name">{props.folder.split(/[\\/]/).filter(Boolean).pop()}</span>
      </button>
      <Menu
        trigger={
          <button type="button" className="btn" disabled={!props.canShare}>
            <Share2 size={16} aria-hidden="true" /> Share
          </button>
        }
        entries={props.share}
      />
      <span className="run-spot">
        <button
          type="button"
          className="btn btn-primary btn-run"
          disabled={!props.canRun}
          onClick={props.onRun}
        >
          Run flow <Play size={16} aria-hidden="true" />
        </button>
        {props.hint && (
          <span className="run-hint" role="status">
            Press Run to see it work
          </span>
        )}
      </span>
    </header>
  );
}
