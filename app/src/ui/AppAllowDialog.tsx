import { inWords, stepUses, type FlowApp } from "../flow/appUse";
import { NameArt } from "./art";
import { Dialog } from "./Dialog";

/**
 * Asked before a flow touches the data of your apps: the first time, and again
 * when it may do more with it than you agreed to.
 */
export function AppAllowDialog(props: {
  apps: FlowApp[];
  /** What a yes goes on to do. */
  then: "run" | "schedule";
  onAllow: () => void;
  onCancel: () => void;
}) {
  return (
    <Dialog
      title="Let this flow use your apps?"
      onClose={props.onCancel}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button type="button" className="btn btn-primary" onClick={props.onAllow}>
            Allow and {props.then}
          </button>
        </>
      }
    >
      <ul className="matches" aria-label="Apps this flow uses">
        {props.apps.map((app) => (
          <li key={app.app} className="flex items-start gap-3">
            <NameArt name={app.app} plug config={{ app: app.app }} />
            <span className="min-w-0 flex-1">
              <strong>{app.name}</strong>
              {stepUses(app.steps, app.changing).map((line) => (
                <span key={line} className="hint block">
                  {line}
                </span>
              ))}
              {app.reaches.length > 0 && (
                <span className="warn block mt-1">
                  This flow also reaches {inWords(app.reaches)}, so what it reads in {app.name} could
                  be sent there.
                </span>
              )}
            </span>
          </li>
        ))}
      </ul>
      <p className="hint mt-3">
        Your answer is kept for this flow as it is now. If the flow changes, you are asked again.
      </p>
    </Dialog>
  );
}
