import { useState } from "react";
import { api } from "../api";
import type { Waiting } from "../flow/runState";
import type { Flow } from "../flow/types";
import { Dialog } from "./Dialog";

export function PasteDialog(props: { onCancel: () => void; onFlow: (flow: Flow) => void }) {
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);

  return (
    <Dialog
      title="Paste a flow"
      onClose={props.onCancel}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!text.trim()}
            onClick={() => api.parseFlow(text).then(props.onFlow, (e) => setError(String(e)))}
          >
            Read flow
          </button>
        </>
      }
    >
      {error && <p className="bad selectable mb-2">{error}</p>}
      <textarea
        className="field mono"
        aria-label="Flow text"
        placeholder="Paste the whole .md file here"
        rows={14}
        autoFocus
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
    </Dialog>
  );
}

export function CheckpointDialog(props: {
  waiting: Waiting;
  onAnswer: (answer: string | null) => void;
}) {
  const [text, setText] = useState(props.waiting.input);
  const { node, plan } = props.waiting;

  return (
    <Dialog
      title={plan ? `Check the plan for ${node}` : `${node} is waiting for you`}
      actions={
        <>
          <button type="button" className="btn btn-danger" onClick={() => props.onAnswer(null)}>
            Reject
          </button>
          <button type="button" className="btn btn-primary" onClick={() => props.onAnswer(text)}>
            Approve
          </button>
        </>
      }
    >
      <p className="selectable mb-2">
        {plan ? "Nothing has been changed yet." : props.waiting.message}
      </p>
      <textarea
        className="field mono"
        aria-label={plan ? "Claude's plan" : "What the next step will receive"}
        rows={12}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <p className="hint mt-1">
        {plan
          ? "When you approve, the step carries out this text. You can change it first."
          : "The next step receives this text. You can change it first."}
      </p>
    </Dialog>
  );
}
