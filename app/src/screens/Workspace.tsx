import { useState } from "react";
import { ChevronDown, FolderOpen, FolderPlus, History } from "../ui/icons";
import type { Talk } from "../useChat";
import { AgentPanel } from "../ui/agent/AgentPanel";
import { FilePreview } from "../ui/FilePreview";
import { FileTree } from "../ui/FileTree";
import { Menu } from "../ui/kit/Menu";
import { NewFolderDialog } from "../ui/NewFolderDialog";

interface Props {
  folder: string;
  recent: string[];
  defaultModel: string;
  talk: Talk;
  /** Asks for a folder with the system's own window. */
  onPickFolder: () => void;
  onFolder: (folder: string) => void;
}

const lastName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/** A folder, its files, and Claude working in it. */
export function Workspace(props: Props) {
  const { folder, talk } = props;
  const [file, setFile] = useState<{ folder: string; path: string } | null>(null);
  const [making, setMaking] = useState(false);
  const shown = file?.folder === folder ? file.path : null;
  /** Each thing Claude finishes may have changed the files. */
  const changes = talk.chat.items.filter((i) => i.type === "tool" && i.state !== "running").length;

  const others = props.recent.filter((used) => used !== folder);

  return (
    <main className="main">
      <header className="bar">
        <h1 className="folder-title" title={folder}>
          {folder ? lastName(folder) : "No folder"}
        </h1>
        <span className="hint folder-path">{folder}</span>
        <span className="grow" />
        <button type="button" className="btn" onClick={props.onPickFolder}>
          <FolderOpen size={16} aria-hidden="true" /> Open folder…
        </button>
        <button type="button" className="btn" onClick={() => setMaking(true)}>
          <FolderPlus size={16} aria-hidden="true" /> New folder…
        </button>
        <Menu
          trigger={
            <button type="button" className="btn btn-quiet" disabled={!others.length}>
              <History size={16} aria-hidden="true" /> Recent <ChevronDown size={14} aria-hidden="true" />
            </button>
          }
          entries={others.map((used) => ({ label: used, run: () => props.onFolder(used) }))}
        />
      </header>

      <div className="work" data-file={shown ? "" : undefined}>
        {folder && (
          <FileTree
            key={folder}
            folder={folder}
            selected={shown}
            onSelect={(path) => setFile({ folder, path })}
            changes={changes}
          />
        )}
        {shown && (
          <FilePreview
            key={`${folder}/${shown}`}
            folder={folder}
            path={shown}
            changes={changes}
            onClose={() => setFile(null)}
          />
        )}
        <AgentPanel talk={talk} folder={folder} defaultModel={props.defaultModel} />
      </div>

      {making && (
        <NewFolderDialog
          onClose={() => setMaking(false)}
          onMade={(made) => {
            setMaking(false);
            props.onFolder(made);
          }}
        />
      )}
    </main>
  );
}
