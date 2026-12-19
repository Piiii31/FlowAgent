import { useEffect, useState } from "react";
import { api, type Pack, type PackChoices, type PackFrom } from "../api";
import { fileName } from "../flow/form";
import { sizeText, startBlank } from "../flow/pack";
import { Dialog } from "./Dialog";
import { Copy, Download } from "./icons";
import { showToast } from "./kit/toasts";

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** What the file holds, and what the person can leave out of it. */
export function PackInside(props: {
  pack: Pack;
  blank: string[];
  include: boolean;
  onBlank: (name: string, leave: boolean) => void;
  onInclude: (include: boolean) => void;
}) {
  const { pack } = props;
  const can = pack.built.filter((file) => file.left_out === null);
  return (
    <>
      <h3 className="font-extrabold mt-3">What is inside</h3>
      <ul>
        <li>
          {count(pack.steps, "step")}
          {pack.flows.length > 0 && `, using ${count(pack.flows.length, "flow")} of its own`}
        </li>
        {pack.notes > 0 && <li>{count(pack.notes, "note")} on the board</li>}
        {pack.models.length > 0 && <li>Models it asks for: {pack.models.join(", ")}</li>}
        {pack.permissions.length > 0 && <li>Its steps may use: {pack.permissions.join(", ")}</li>}
        {pack.learned && <li>What was learned from its runs</li>}
        <li>Size: {sizeText(pack.bytes)}</li>
      </ul>

      {pack.values.length > 0 && (
        <fieldset className="mt-3 publish-choice">
          <legend className="font-extrabold">Values written in it</legend>
          <p className="hint">Tick one to leave it empty. Whoever opens the file is then asked for it.</p>
          {pack.values.map((value) => (
            <label key={value.name}>
              <input
                type="checkbox"
                checked={props.blank.includes(value.name)}
                onChange={(event) => props.onBlank(value.name, event.target.checked)}
              />
              <span>
                <strong>{value.name}</strong> <span className="hint wrap-anywhere">{value.value}</span>
              </span>
            </label>
          ))}
        </fieldset>
      )}

      {pack.built.length > 0 && (
        <fieldset className="mt-3 publish-choice">
          <legend className="font-extrabold">Built files</legend>
          <label>
            <input
              type="checkbox"
              checked={props.include}
              disabled={can.length === 0}
              onChange={(event) => props.onInclude(event.target.checked)}
            />
            <span>
              <strong>Include the built files</strong>{" "}
              <span className="hint">
                {count(can.length, "file")}, {sizeText(can.reduce((all, file) => all + file.bytes, 0))}
              </span>
            </span>
          </label>
          <ul className="scroll-box">
            {pack.built.map((file) => (
              <li key={file.path}>
                <code className="mono wrap-anywhere">{file.path}</code>{" "}
                <span className="hint">
                  {file.left_out ? `left out: ${file.left_out}` : sizeText(file.bytes)}
                </span>
              </li>
            ))}
          </ul>
        </fieldset>
      )}

      {pack.blocks.length > 0 && (
        <div className="bad mt-3" role="alert">
          <p>It cannot be saved as it is. Change these first:</p>
          <ul>
            {pack.blocks.map((block) => (
              <li key={block}>{block}</li>
            ))}
          </ul>
        </div>
      )}
    </>
  );
}

/** Shows what would be shared, then saves it as one file. */
export function PackDialog(props: { from: PackFrom; onClose: () => void }) {
  // Not chosen until the values are known.
  const [blank, setBlank] = useState<string[] | null>(null);
  const [include, setInclude] = useState(false);
  const [pack, setPack] = useState<Pack | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { flow, path, folder } = props.from;

  const choices = (from: Pack | null): PackChoices => ({
    blank: blank ?? [],
    files: include && from ? from.built.filter((f) => f.left_out === null).map((f) => f.path) : [],
  });

  useEffect(() => {
    let live = true;
    setBusy(true);
    const from = { flow, path, folder };
    api.packFlow(from, choices(pack)).then(
      (made) => {
        if (!live) return;
        setError(null);
        if (blank === null) {
          const first = startBlank(made.values);
          setBlank(first);
          // Made again with those left empty before it can be saved.
          if (first.length > 0) return;
        }
        setPack(made);
        setBusy(false);
      },
      (e) => {
        if (!live) return;
        setError(String(e));
        setBusy(false);
      },
    );
    return () => {
      live = false;
    };
    // `pack` is left out: it is what this makes, and the list of files in it does not change.
  }, [flow, path, folder, blank, include]);

  const ready = pack !== null && !busy && pack.blocks.length === 0;

  const save = async () => {
    if (!pack) return;
    setError(null);
    try {
      const to = await api.pickSaveFile(fileName(pack.name));
      if (!to) return;
      await api.savePack(props.from, choices(pack), to);
      showToast({ kind: "done", text: "Saved. Send that file to whoever should have it." });
      props.onClose();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Dialog
      title="Share as one file"
      onClose={props.onClose}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="btn"
            disabled={!ready}
            onClick={() => {
              void navigator.clipboard.writeText(pack!.text);
              showToast({ kind: "done", text: "Copied. It can be pasted into Noon." });
            }}
          >
            <Copy size={15} aria-hidden="true" /> Copy the text
          </button>
          <button type="button" className="btn btn-primary" disabled={!ready} onClick={() => void save()}>
            <Download size={15} aria-hidden="true" /> Save file…
          </button>
        </>
      }
    >
      <p>
        One file that anyone can open in Noon. It never holds your chat, your keys or the folders of
        this computer.
      </p>
      {!pack && !error && <p className="hint mt-3">Looking through it…</p>}
      {pack && (
        <>
          <PackInside
            pack={pack}
            blank={blank ?? []}
            include={include}
            onBlank={(name, leave) =>
              setBlank((now) => [...(now ?? []).filter((n) => n !== name), ...(leave ? [name] : [])])
            }
            onInclude={setInclude}
          />
          <details className="mt-2">
            <summary>Read the whole file</summary>
            <pre className="mono selectable scroll-box" tabIndex={0} aria-label="The file that would be saved">
              {pack.text}
            </pre>
          </details>
        </>
      )}
      {error && (
        <p className="bad selectable mt-3" role="alert">
          {error}
        </p>
      )}
    </Dialog>
  );
}
