import { useState } from "react";
import { api } from "../api";
import { savedName, whatToShow } from "../flow/output";
import type { OutputShow } from "../flow/types";
import { Reader } from "./Reader";
import { Artifacts } from "./Artifacts";
import { Copy, Save } from "./icons";

/**
 * What an Output step was given, shown as what it is: the picture, the table or the video a step
 * saved, or its words. Nothing in it is run. A copy can be saved from here.
 */
export function OutputPreview(props: {
  /** What it was given. Nothing yet, until the flow has run. */
  text: string | undefined;
  show: OutputShow | undefined;
  name: string | undefined;
  folder: string;
}) {
  const [said, setSaid] = useState<string | null>(null);
  if (props.text === undefined) {
    return (
      <p className="hint">Run the flow, and what it makes is shown here as what it is. You can save a copy from here.</p>
    );
  }
  const shown = whatToShow(props.text, props.show);
  const save = () => {
    setSaid(null);
    api
      .saveAnswer(savedName(props.name), props.text ?? "")
      .then((where) => where && setSaid(`Saved to ${where}`))
      .catch((error: unknown) => setSaid(String(error)));
  };

  return (
    <div className="output-preview">
      {shown.note && <p className="hint">{shown.note}</p>}
      {shown.how === "files" ? (
        <Artifacts text={shown.files.map((file) => file.path).join("\n")} folder={props.folder} />
      ) : (
        <>
          <Reader text={props.text} mode="preview" files={false} />
          <div className="row">
            <button type="button" className="btn btn-small" onClick={save}>
              <Save size={14} aria-hidden="true" /> Save a copy
            </button>
            <button
              type="button"
              className="btn btn-small btn-quiet"
              onClick={() => void navigator.clipboard?.writeText(props.text ?? "")}
            >
              <Copy size={14} aria-hidden="true" /> Copy
            </button>
          </div>
        </>
      )}
      {said && (
        <p className="hint selectable" role="status">
          {said}
        </p>
      )}
    </div>
  );
}
