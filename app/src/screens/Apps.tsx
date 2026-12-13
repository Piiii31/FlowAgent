import { useState } from "react";
import type { AppInfo, BuildRequest } from "../api";
import { appLetter, appLine, sitesLine, waitingSites } from "../flow/apps";
import type { BuildJob } from "../useBuild";
import { BuildDialog } from "../ui/BuildDialog";
import { Dialog } from "../ui/Dialog";
import { Check } from "../ui/fields";
import { Download, LayoutGrid, Plus, Trash2 } from "../ui/icons";
import { Waves } from "../ui/Waves";

/** The person's own small apps. Each one opens in a window of its own. */
export function Apps(props: {
  /** `null` while the list is being read. */
  apps: AppInfo[] | null;
  pinned: string[];
  onOpen: (app: AppInfo) => void;
  onPin: (app: AppInfo) => void;
  onDelete: (app: AppInfo) => void;
  /** The app Claude is building, or the one that just failed. */
  job: BuildJob | null;
  folder: string;
  defaultModel: string | null;
  onBuild: (request: BuildRequest, name: string) => void;
  onStop: () => void;
  onDismiss: () => void;
  onBack: (app: AppInfo) => void;
  /** Chooses an app someone sent, to look at. */
  onAddFile: () => void;
  onShare: (app: AppInfo, includeData: boolean) => void;
  onAllowSites: (app: AppInfo) => void;
  onBlockSites: (app: AppInfo) => void;
  /** The button whose flow is running. */
  running: { app: string; button: string } | null;
  onChooseFlow: (app: AppInfo, button: string) => void;
  onRemoveFlow: (app: AppInfo, button: string) => void;
  onStopRun: () => void;
}) {
  const [sharing, setSharing] = useState<{ app: AppInfo; includeData: boolean } | null>(null);
  const [doomed, setDoomed] = useState<AppInfo | null>(null);
  const [asking, setAsking] = useState<{ app: AppInfo | null } | null>(null);
  const [going, setGoing] = useState<AppInfo | null>(null);
  const now = Date.now();
  // One at a time: each build costs money, and two could change the same app.
  const busy = props.job !== null && !props.job.failed;

  return (
    <main className="screen apps">
      <header className="home-hello">
        <h1>Apps</h1>
        <p>Small tools of your own. Each runs in its own window and cannot reach FlowAgent or your files.</p>
      </header>
      <ul className="app-grid" aria-label="Start">
        <li>
          <button
            type="button"
            className="action-card"
            data-featured
            disabled={busy}
            onClick={() => setAsking({ app: null })}
          >
            <span className="badge" data-tone="lime" aria-hidden="true">
              <Plus size={19} />
            </span>
            <strong>Build an app</strong>
            <span className="hint">Say what you need. Claude makes it.</span>
          </button>
        </li>
        <li>
          <button type="button" className="action-card" onClick={props.onAddFile}>
            <span className="badge" data-tone="rose" aria-hidden="true">
              <Download size={19} />
            </span>
            <strong>Add from a file</strong>
            <span className="hint">Open an app someone sent you.</span>
          </button>
        </li>
      </ul>
      {props.job && <BuildCard job={props.job} onStop={props.onStop} onDismiss={props.onDismiss} />}
      {props.apps?.length === 0 && (
        <div className="page-empty">
          <span className="badge badge-big" data-tone="lime" aria-hidden="true">
            <LayoutGrid size={24} />
          </span>
          <h2>No apps yet</h2>
          <p>
            An app is something like a calculator or a list of your customers, with its own saved data. Press
            Build an app and say what you need, or add one someone sent you.
          </p>
          <Waves />
        </div>
      )}
      {(props.apps?.length ?? 0) > 0 && (
        <div className="home-title-row">
          <h2>Your apps</h2>
          <span className="hint">{props.apps?.length}</span>
        </div>
      )}
      <ul className="app-grid app-list">
        {props.apps?.map((app, at) => {
          const pinned = props.pinned.includes(app.id);
          return (
            <li key={app.id} className="card app-card">
              <div className="app-head">
                <span className="app-tile" data-tone={at % 2 ? "rose" : "lime"} aria-hidden="true">
                  {appLetter(app.name)}
                </span>
                <div className="min-w-0 flex-1">
                  <h2 className="app-name">{app.name}</h2>
                  <p className="hint">{appLine(app, now)}</p>
                </div>
                <button
                  type="button"
                  className="btn btn-small btn-quiet -mr-2 self-start px-1.5"
                  aria-label={`Delete ${app.name}`}
                  title="Delete"
                  onClick={() => setDoomed(app)}
                >
                  <Trash2 size={16} />
                </button>
              </div>
              <p className="app-about">{app.description}</p>
              {app.sites.length > 0 && (
                <div className="app-sites">
                  <p className="hint selectable">{sitesLine(app)}</p>
                  {waitingSites(app).length > 0 && (
                    <button
                      type="button"
                      className="btn btn-small btn-quiet"
                      aria-label={`Allow internet for ${app.name}`}
                      onClick={() => props.onAllowSites(app)}
                    >
                      Allow internet
                    </button>
                  )}
                  {app.allowedSites.length > 0 && (
                    <button
                      type="button"
                      className="btn btn-small btn-quiet"
                      aria-label={`Turn internet off for ${app.name}`}
                      onClick={() => props.onBlockSites(app)}
                    >
                      Turn internet off
                    </button>
                  )}
                </div>
              )}
              {app.buttons.length > 0 && (
                <div className="app-buttons">
                  <h3 className="hint">Buttons that run a flow</h3>
                  <ul>
                    {app.buttons.map((button) => {
                      const running = props.running?.app === app.id && props.running.button === button.name;
                      const of = `${button.name} in ${app.name}`;
                      return (
                        <li key={button.name}>
                          <p className="app-button-name">{button.name}</p>
                          {button.about && <p className="hint">{button.about}</p>}
                          <p className="hint selectable">
                            {button.flowName ? `Runs ${button.flowName}` : "No flow picked"}
                          </p>
                          <div className="app-button-actions">
                            <button
                              type="button"
                              className="btn btn-small"
                              aria-label={`${button.flow ? "Change" : "Choose"} flow for ${of}`}
                              onClick={() => props.onChooseFlow(app, button.name)}
                            >
                              {button.flow ? "Change flow" : "Choose flow"}
                            </button>
                            {button.flow && (
                              <button
                                type="button"
                                className="btn btn-small btn-quiet"
                                aria-label={`Remove flow for ${of}`}
                                onClick={() => props.onRemoveFlow(app, button.name)}
                              >
                                Remove flow
                              </button>
                            )}
                            {running && (
                              <>
                                <span className="hint" role="status">
                                  Running now
                                </span>
                                <button
                                  type="button"
                                  className="btn btn-small"
                                  aria-label={`Stop ${of}`}
                                  onClick={props.onStopRun}
                                >
                                  Stop
                                </button>
                              </>
                            )}
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                </div>
              )}
              <div className="app-actions">
                <button
                  type="button"
                  className="btn btn-primary"
                  aria-label={`Open ${app.name}`}
                  onClick={() => props.onOpen(app)}
                >
                  Open
                </button>
                <button
                  type="button"
                  className="btn btn-small"
                  aria-label={`Change ${app.name}`}
                  disabled={busy}
                  onClick={() => setAsking({ app })}
                >
                  Change
                </button>
                <button
                  type="button"
                  className="btn btn-small"
                  aria-label={`Share ${app.name}`}
                  onClick={() => setSharing({ app, includeData: false })}
                >
                  Share
                </button>
              </div>
              <div className="app-more">
                <button
                  type="button"
                  className="btn btn-small btn-quiet"
                  aria-pressed={pinned}
                  onClick={() => props.onPin(app)}
                >
                  {pinned ? "In the side bar" : "Pin to side bar"}
                </button>
                {app.previous !== null && (
                  <button type="button" className="btn btn-small btn-quiet" disabled={busy} onClick={() => setGoing(app)}>
                    Go back to version {app.previous}
                  </button>
                )}
              </div>
            </li>
          );
        })}
      </ul>
      {asking && (
        <BuildDialog
          app={asking.app}
          folder={props.folder}
          defaultModel={props.defaultModel}
          onCancel={() => setAsking(null)}
          onBuild={(request) => {
            setAsking(null);
            props.onBuild(request, asking.app?.name ?? "");
          }}
        />
      )}
      {sharing && (
        <Dialog
          title={`Share ${sharing.app.name}?`}
          onClose={() => setSharing(null)}
          actions={
            <>
              <button type="button" className="btn" onClick={() => setSharing(null)}>
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  setSharing(null);
                  props.onShare(sharing.app, sharing.includeData);
                }}
              >
                Save the file
              </button>
            </>
          }
        >
          <p>You get one file. Send it to anyone who has FlowAgent.</p>
          {sharing.app.hasData && (
            <div className="mt-2">
              <Check
                label="Include my data"
                hint="Everything you saved in the app goes with it."
                checked={sharing.includeData}
                onChange={(includeData) => setSharing({ ...sharing, includeData })}
              />
            </div>
          )}
        </Dialog>
      )}
      {going && (
        <Dialog
          title={`Go back to version ${going.previous}?`}
          onClose={() => setGoing(null)}
          actions={
            <>
              <button type="button" className="btn" onClick={() => setGoing(null)}>
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  setGoing(null);
                  props.onBack(going);
                }}
              >
                Go back
              </button>
            </>
          }
        >
          <p>
            {going.name} goes back to how it was in version {going.previous}. What you saved in it stays.
          </p>
        </Dialog>
      )}
      {doomed && (
        <Dialog
          title={`Delete ${doomed.name}?`}
          onClose={() => setDoomed(null)}
          actions={
            <>
              <button type="button" className="btn" onClick={() => setDoomed(null)}>
                Keep it
              </button>
              <button
                type="button"
                className="btn btn-danger"
                onClick={() => {
                  setDoomed(null);
                  props.onDelete(doomed);
                }}
              >
                Delete
              </button>
            </>
          }
        >
          <p>
            {doomed.hasData
              ? "This deletes the app and everything you saved in it. It cannot be undone."
              : "This deletes the app. It cannot be undone."}
          </p>
        </Dialog>
      )}
    </main>
  );
}

/** What is happening to the app being built, or why it did not work. */
function BuildCard(props: { job: BuildJob; onStop: () => void; onDismiss: () => void }) {
  const { job } = props;
  if (job.failed) {
    return (
      <div className="card" role="alert">
        <h2 className="app-name">{job.change ? `${job.name} was not changed` : "The app was not built"}</h2>
        <p className="selectable app-why">{job.failed.charAt(0).toUpperCase() + job.failed.slice(1)}</p>
        {job.change && <p className="hint">It is as it was before.</p>}
        <button type="button" className="btn btn-small mt-1" onClick={props.onDismiss}>
          Close
        </button>
      </div>
    );
  }
  return (
    <div className="card" role="status">
      <h2 className="app-name">{job.change ? `Changing ${job.name}` : "Building your app"}</h2>
      {job.lines.length === 0 && <p className="font-semibold">Starting Claude</p>}
      {job.lines.map((line, at) => (
        <p key={`${line}${at}`} className={at === job.lines.length - 1 ? "font-semibold" : "hint"}>
          {line}
        </p>
      ))}
      <button type="button" className="btn btn-small mt-1" onClick={props.onStop}>
        Stop
      </button>
      <p className="hint mt-1">This can take a few minutes. You can do other things meanwhile.</p>
    </div>
  );
}
