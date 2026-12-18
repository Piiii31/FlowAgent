import { useContext, useEffect, useMemo, useState } from "react";
import { api, type ArtifactFile } from "../api";
import { artifactsIn, parseTable, sizeText, type Mention } from "../flow/artifacts";
import { ExternalLink, FolderOpen, LoaderCircle, Save } from "./icons";
import { Workdir } from "./workdir";

type Reading = { state: "loading" } | { state: "failed"; why: string } | { state: "ready"; file: ArtifactFile };

/** What a file looks like once it has been read. Nothing here runs anything: a picture is drawn,
    a sound and a video play in the page's own player, a table is cells of plain text. */
export function ArtifactBody({ file }: { file: ArtifactFile }) {
  const source = file.data ? `data:${file.mime};base64,${file.data}` : null;
  if (file.kind === "image" && source) {
    return <img className="artifact-image" src={source} alt={`${file.name}, made by this step`} />;
  }
  if (file.kind === "video" && source) {
    return <video className="artifact-video" src={source} controls aria-label={file.name} />;
  }
  if (file.kind === "audio" && source) {
    return <audio className="artifact-audio" src={source} controls aria-label={file.name} />;
  }
  if (file.kind === "table" && file.text !== null) return <Table text={file.text} name={file.name} />;
  if (file.kind === "text" && file.text !== null) {
    return (
      <pre className="artifact-text mono selectable" tabIndex={0}>
        {file.text.length > 4000 ? `${file.text.slice(0, 4000)}…` : file.text}
      </pre>
    );
  }
  return null;
}

function Table({ text, name }: { text: string; name: string }) {
  const { rows, cut } = useMemo(() => parseTable(text), [text]);
  if (rows.length === 0) return <p className="hint">This table is empty.</p>;
  const [head, ...body] = rows;
  return (
    <div className="artifact-table" tabIndex={0} role="region" aria-label={`${name}, as a table`}>
      <table>
        <thead>
          <tr>
            {head.map((cell, at) => (
              <th key={at} scope="col">
                {cell}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {body.map((row, at) => (
            <tr key={at}>
              {row.map((cell, column) => (
                <td key={column}>{cell}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {cut && <p className="hint">Only the first rows and columns are shown. Open the file to see all of it.</p>}
    </div>
  );
}

function ArtifactCard({ mention, folder }: { mention: Mention; folder: string }) {
  const [reading, setReading] = useState<Reading>({ state: "loading" });
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    setReading({ state: "loading" });
    api
      .artifactRead(folder, mention.path)
      .then((file) => current && setReading({ state: "ready", file }))
      .catch((error: unknown) => current && setReading({ state: "failed", why: String(error) }));
    return () => {
      current = false;
    };
  }, [folder, mention.path]);

  const act = (reveal: boolean) => {
    setFailed(null);
    api.artifactOpen(folder, mention.path, reveal).catch((error: unknown) => setFailed(String(error)));
  };

  const saveCopy = (name: string) => {
    setFailed(null);
    api.artifactSaveCopy(folder, mention.path, name).catch((error: unknown) => setFailed(String(error)));
  };

  if (reading.state === "loading") {
    return (
      <p className="hint artifact-wait" role="status">
        <LoaderCircle size={14} aria-hidden="true" /> {`Looking for ${mention.path}…`}
      </p>
    );
  }
  if (reading.state === "failed") return <p className="hint selectable">{reading.why}</p>;

  const { file } = reading;
  return (
    <figure className="artifact">
      <figcaption>
        <strong className="selectable">{file.name}</strong> <span className="hint">{sizeText(file.bytes)}</span>
      </figcaption>
      <ArtifactBody file={file} />
      {file.note && <p className="hint">{file.note}</p>}
      <div className="row">
        {file.openable && (
          <button type="button" className="btn btn-small" onClick={() => act(false)}>
            <ExternalLink size={14} aria-hidden="true" /> Open
          </button>
        )}
        <button type="button" className="btn btn-small btn-quiet" onClick={() => saveCopy(file.name)}>
          <Save size={14} aria-hidden="true" /> Save a copy
        </button>
        <button type="button" className="btn btn-small btn-quiet" onClick={() => act(true)}>
          <FolderOpen size={14} aria-hidden="true" /> Show in folder
        </button>
      </div>
      {failed && <p className="bad selectable">{failed}</p>}
    </figure>
  );
}

/**
 * The files an answer says it made, shown as what they are. Nothing is shown for an answer with no
 * file in it, or when the folder is not known.
 */
export function Artifacts({ text, folder }: { text: string; folder?: string }) {
  const own = useContext(Workdir);
  const where = folder ?? own;
  const found = useMemo(() => artifactsIn(text), [text]);
  if (!where || found.length === 0) return null;
  return (
    <section className="artifacts" aria-label="Files this step made">
      {found.map((mention) => (
        <ArtifactCard key={mention.path} mention={mention} folder={where} />
      ))}
    </section>
  );
}
