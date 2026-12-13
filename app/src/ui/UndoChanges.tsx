import { useEffect, useState } from "react";
import { api, type AppInfo } from "../api";
import { Dialog } from "./Dialog";
import { Undo2 } from "./icons";
import { showToast } from "./kit/toasts";

export function UndoQuestion(props: { name: string; onYes: () => void; onNo: () => void }) {
  return (
    <Dialog
      title="Undo the changes of this run?"
      onClose={props.onNo}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onNo}>
            Cancel
          </button>
          <button type="button" className="btn btn-danger" onClick={props.onYes}>
            Undo changes
          </button>
        </>
      }
    >
      <p>Put {props.name} back as it was before this run?</p>
      <p className="hint mt-2">Changes made since, also your own, are lost.</p>
    </Dialog>
  );
}

/**
 * A button for each app whose data the run changed. `status` is there to look
 * again once a run on screen ends.
 */
export function UndoChanges({ run, status }: { run: string; status?: string }) {
  const [apps, setApps] = useState<AppInfo[]>([]);
  const [asking, setAsking] = useState<AppInfo | null>(null);

  useEffect(() => {
    let live = true;
    api.appChanges(run).then(
      (changed) => live && setApps(changed),
      () => live && setApps([]),
    );
    return () => {
      live = false;
    };
  }, [run, status]);

  const undo = (app: AppInfo) => {
    setAsking(null);
    api.appUndo(run, app.id).then(
      () => {
        setApps((all) => all.filter((other) => other.id !== app.id));
        showToast({ kind: "done", text: `${app.name} is as it was before the run.` });
      },
      (e) => showToast({ kind: "error", text: String(e) }),
    );
  };

  return (
    <>
      {apps.map((app) => (
        <button key={app.id} type="button" className="btn btn-small" onClick={() => setAsking(app)}>
          <Undo2 size={14} aria-hidden="true" /> Undo changes to {app.name}
        </button>
      ))}
      {asking && (
        <UndoQuestion name={asking.name} onYes={() => undo(asking)} onNo={() => setAsking(null)} />
      )}
    </>
  );
}
