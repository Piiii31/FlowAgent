import type { AppInfo } from "../api";
import { waitingSites } from "../flow/apps";
import { Dialog } from "./Dialog";

/**
 * Asked before an app may reach the sites it lists: when it is opened, and from
 * its card. The yes is for this computer only, and never goes with the app.
 */
export function SitesDialog(props: {
  app: AppInfo;
  /** Whether the app is opened after the answer. */
  opening: boolean;
  onAllow: () => void;
  onOffline: () => void;
  onCancel: () => void;
}) {
  return (
    <Dialog
      title={`Let ${props.app.name} reach the internet?`}
      onClose={props.onCancel}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          {props.opening && (
            <button type="button" className="btn" onClick={props.onOffline}>
              Open offline
            </button>
          )}
          <button type="button" className="btn btn-primary" onClick={props.onAllow}>
            {props.opening ? "Allow and open" : "Allow"}
          </button>
        </>
      }
    >
      <p>It wants to reach:</p>
      <ul className="site-list selectable">
        {waitingSites(props.app).map((site) => (
          <li key={site}>{site}</li>
        ))}
      </ul>
      <p className="mt-2">
        What you type in it, and what it keeps, can be sent there. Allow it only if you trust this app.
      </p>
      {props.app.received && <p className="warn mt-2">Someone else made this app.</p>}
      <p className="hint mt-2">You can turn this off again under Apps.</p>
    </Dialog>
  );
}
