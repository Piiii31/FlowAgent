import { useEffect, useRef, useState } from "react";
import { inWords } from "../flow/appUse";
import { permissionSentence } from "../flow/permissions";
import type { PressState } from "../flow/press";
import { risks } from "../flow/risks";
import { Dialog } from "./Dialog";
import { Check } from "./fields";

/**
 * What a button in an app leads to: the question before its flow runs, the wait
 * while it does, or why it did not.
 */
export function PressDialog(props: {
  state: PressState;
  /** Where the flow works. */
  folder: string;
  onRun: () => void;
  onCancel: () => void;
  onStop: () => void;
  onHide: () => void;
  onClose: () => void;
  /** Picks a flow for the button. */
  onPick: () => void;
}) {
  const { state } = props;
  const { press } = state;
  // The one that does nothing has the keys: they may still be typing in the app.
  const safe = useRef<HTMLButtonElement>(null);
  useEffect(() => safe.current?.focus(), [state.stage]);
  // The press that was ticked for, so a tick never carries over to the next.
  const which = `${state.app}:${state.ask}`;
  const [ticked, setTicked] = useState<string | null>(null);

  if (state.stage === "failed") {
    return (
      <Dialog
        title={`“${state.button}” did not run`}
        onClose={props.onClose}
        actions={
          <>
            <button ref={safe} type="button" className="btn" onClick={props.onClose}>
              Close
            </button>
            <button type="button" className="btn btn-primary" onClick={props.onPick}>
              Pick a flow
            </button>
          </>
        }
      >
        <p role="alert" className="selectable">
          {state.problem}
        </p>
      </Dialog>
    );
  }
  if (!press) return null;

  if (state.stage === "running") {
    return (
      <Dialog
        title={`Running ${press.flowName}`}
        onClose={props.onHide}
        actions={
          <>
            <button type="button" className="btn" disabled={!state.run} onClick={props.onStop}>
              Stop
            </button>
            <button ref={safe} type="button" className="btn btn-primary" onClick={props.onHide}>
              Hide
            </button>
          </>
        }
      >
        <p role="status">
          {state.closed
            ? `${press.appName} was closed. The answer is kept under Runs.`
            : `The answer goes back to ${press.appName}.`}
        </p>
        <p className="hint">
          Hide this to go on working.{!state.closed && " The run is kept under Runs."}
        </p>
      </Dialog>
    );
  }

  // As strict as running it by hand: the words come from the app.
  const warnings = risks(press);

  return (
    <Dialog
      title={`Run a flow for ${press.appName}?`}
      onClose={props.onCancel}
      actions={
        <>
          <button ref={safe} type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={warnings.length > 0 && ticked !== which}
            onClick={props.onRun}
          >
            Run
          </button>
        </>
      }
    >
      <p>
        {press.appName} asks to run <strong>{press.flowName}</strong> (its button “{state.button}”).
      </p>
      <ul className="press-facts">
        <li>
          Spends at most ${press.budgetUsd.toFixed(2)}
          {press.givenLimit && " (the flow has no limit of its own)"}.
        </li>
        <li className="selectable">Works in {props.folder}.</li>
        <li>{permissionSentence(press.permissions, warnings.length > 0)}</li>
        {press.apps.map((app) => (
          <li key={app.app}>
            Uses your app {app.name}.{app.changing.length > 0 && ` It may change what ${app.name} keeps.`}
          </li>
        ))}
      </ul>
      {press.sends === null ? (
        <p className="mt-2">The app sends the flow nothing.</p>
      ) : (
        <>
          <p className="mt-2" id="press-sends">
            The app tells the flow:
          </p>
          <pre className="press-text selectable" tabIndex={0} aria-labelledby="press-sends">
            {press.sends}
          </pre>
        </>
      )}
      {press.reaches.length > 0 && (
        <p className="warn mt-2">
          This flow also reaches {inWords(press.reaches)}, so what it is told could be sent there.
        </p>
      )}
      {warnings.length > 0 && (
        <div className="bad mt-2">
          {warnings.map((line) => (
            <p key={line}>{line}</p>
          ))}
          <Check
            checked={ticked === which}
            onChange={(yes) => setTicked(yes ? which : null)}
            label="I have read this and want it to run"
          />
        </div>
      )}
    </Dialog>
  );
}
