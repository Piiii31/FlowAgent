import { useEffect, useState } from "react";
import { api, type Preview } from "../api";
import { FolderSearch, X } from "./icons";
import { IconButton } from "./kit/IconButton";

interface Props {
  folder: string;
  path: string;
  /** Grows when something may have changed the file. */
  changes: number;
  onClose: () => void;
}

/** What is in a file. It is shown, not edited or run. */
export function FilePreview({ folder, path, changes, onClose }: Props) {
  const [preview, setPreview] = useState<Preview | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    api.folderRead(folder, path).then(
      (found) => current && (setPreview(found), setError(null)),
      (e) => current && setError(String(e)),
    );
    return () => {
      current = false;
    };
  }, [folder, path, changes]);

  return (
    <section className="preview" aria-label={`The file ${path}`}>
      <header className="preview-head">
        <h2 className="mono grow">{path}</h2>
        <IconButton
          label="Show in its folder"
          icon={<FolderSearch size={16} aria-hidden="true" />}
          onClick={() => api.folderReveal(folder, path).catch((e) => setError(String(e)))}
        />
        <IconButton label="Close the file" icon={<X size={16} aria-hidden="true" />} onClick={onClose} />
      </header>
      {error && <p className="bad selectable m-3">{error}</p>}
      {preview && preview.text === null && (
        <p className="hint m-3">This file is not text, so it is not shown.</p>
      )}
      {preview?.text === "" && <p className="hint m-3">This file is empty.</p>}
      {preview?.text && <pre className="preview-text mono selectable">{preview.text}</pre>}
      {preview?.truncated && preview.text !== null && (
        <p className="hint m-3">Only the start of this file is shown.</p>
      )}
    </section>
  );
}
