import { useEffect, useState } from "react";
import { api, type Entry } from "../api";
import { ChevronDown, ChevronRight, File, RefreshCw } from "./icons";
import { IconButton } from "./kit/IconButton";

interface Props {
  folder: string;
  selected: string | null;
  onSelect: (path: string) => void;
  /** Grows when something may have changed the files. */
  changes: number;
}

/** The files of the working folder, a level at a time. */
export function FileTree({ folder, selected, onSelect, changes }: Props) {
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [lists, setLists] = useState<Record<string, Entry[]>>({});
  const [error, setError] = useState<string | null>(null);
  const [again, setAgain] = useState(0);

  useEffect(() => {
    let current = true;
    const read = async (dir: string) => [dir, await api.folderList(folder, dir)] as const;
    // A folder that has gone since it was opened is simply left out.
    Promise.allSettled(["", ...open].map(read)).then((found) => {
      if (!current) return;
      setLists(Object.fromEntries(found.flatMap((r) => (r.status === "fulfilled" ? [r.value] : []))));
      setError(found[0].status === "rejected" ? String(found[0].reason) : null);
    });
    return () => {
      current = false;
    };
  }, [folder, open, changes, again]);

  const toggle = (path: string) => {
    const next = new Set(open);
    if (!next.delete(path)) next.add(path);
    setOpen(next);
  };

  const level = (dir: string) => (
    <ul className="tree">
      {lists[dir]?.map((entry) => {
        const path = dir ? `${dir}/${entry.name}` : entry.name;
        const expanded = entry.dir && open.has(path);
        const Icon = entry.dir ? (expanded ? ChevronDown : ChevronRight) : File;
        return (
          <li key={entry.name}>
            <button
              type="button"
              className="tree-row"
              aria-expanded={entry.dir ? expanded : undefined}
              aria-current={selected === path ? "true" : undefined}
              title={path}
              onClick={() => (entry.dir ? toggle(path) : onSelect(path))}
            >
              <Icon size={14} aria-hidden="true" />
              <span>{entry.name}</span>
            </button>
            {expanded && level(path)}
          </li>
        );
      })}
      {lists[dir]?.length === 0 && <li className="hint tree-none">Empty</li>}
    </ul>
  );

  return (
    <nav className="files" aria-label="Files in the working folder">
      <div className="flex items-center justify-between">
        <h2 className="side-title">Files</h2>
        <IconButton
          label="Read the folder again"
          icon={<RefreshCw size={14} aria-hidden="true" />}
          onClick={() => setAgain((n) => n + 1)}
        />
      </div>
      {error && <p className="bad selectable">{error}</p>}
      {level("")}
    </nav>
  );
}
