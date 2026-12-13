import { Dialog } from "./Dialog";
import { GithubConnect } from "./GithubConnect";

/** Asks the person to connect GitHub, so that they can publish. */
export function ConnectDialog(props: { onClose: () => void; onChange: () => void }) {
  return (
    <Dialog
      title="Connect to GitHub"
      onClose={props.onClose}
      actions={
        <button type="button" className="btn btn-primary" onClick={props.onClose}>
          Done
        </button>
      }
    >
      <GithubConnect onChange={props.onChange} />
    </Dialog>
  );
}
