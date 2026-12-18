import { useState } from "react";
import { api } from "../api";
import { chooser, dropWords, fileName } from "../flow/files";
import type { InputKind } from "../flow/types";
import { File, FileText, Folder, Pencil, X } from "./icons";

interface Props {
  /** The input's name, which a drop finds this box by. */
  name: string;
  label: string;
  kind: InputKind;
  value: string;
  folder: string;
  onChange: (value: string) => void;
  /** A file is being dragged over the window. */
  dragging?: boolean;
  /** It is over this very box. */
  over?: boolean;
}

/** A question answered by dropping a file on it or choosing one, with typing as the way out. */
export function FileDrop({ name, label, kind, value, folder, onChange, dragging, over }: Props) {
  const [typing, setTyping] = useState(false);
  const words = dropWords(kind);
  const Mark = kind === "folder" ? Folder : kind === "pdf" ? FileText : File;

  const choose = () => {
    api
      .pickPath(folder, chooser(kind))
      .then((picked) => picked && onChange(picked), () => setTyping(true));
  };

  return (
    <div className="drop-field">
      <span className="label">{label}</span>
      {typing ? (
        <div className="drop-typed">
          <input
            className="field"
            aria-label={label}
            value={value}
            placeholder="Paste a path"
            autoFocus
            onChange={(e) => onChange(e.target.value)}
          />
          <button type="button" className="btn btn-small btn-quiet" onClick={() => setTyping(false)}>
            Done
          </button>
        </div>
      ) : (
        <div
          className={`drop-box${value ? " has" : ""}${dragging ? " ready" : ""}${over ? " over" : ""}`}
          data-drop-input={name}
        >
          <span className="drop-mark" aria-hidden>
            <Mark size={20} />
          </span>
          {value ? (
            <span className="drop-name">
              <strong title={value}>{fileName(value)}</strong>
              <span className="hint">Ready. Drop another to swap it.</span>
            </span>
          ) : (
            <span className="drop-name">
              <strong>{words.title}</strong>
              <span className="hint">or use the button</span>
            </span>
          )}
          <span className="drop-actions">
            <button type="button" className="btn btn-small btn-quiet" onClick={choose}>
              {value ? "Change" : words.button}
            </button>
            <button
              type="button"
              className="icon-btn"
              aria-label={`Type a path for ${label}`}
              title="Type or paste a path"
              onClick={() => setTyping(true)}
            >
              <Pencil size={15} />
            </button>
            {value && (
              <button
                type="button"
                className="icon-btn"
                aria-label={`Clear ${label}`}
                title="Clear"
                onClick={() => onChange("")}
              >
                <X size={15} />
              </button>
            )}
          </span>
        </div>
      )}
    </div>
  );
}
