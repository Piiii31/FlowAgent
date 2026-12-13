import { SWITCHES, type Group } from "../flow/permissions";
import { Dialog } from "./Dialog";

/** A step card never turns on a permission by itself: it asks here first. */
export function AllowDialog(props: {
  /** The card that needs them. */
  card: string;
  needs: Group[];
  onCancel: () => void;
  /** Adds the step and leaves what steps may do as it is. */
  onWithout: () => void;
  onAllow: () => void;
}) {
  const needed = SWITCHES.filter(({ group }) => props.needs.includes(group));
  return (
    <Dialog
      title={`Allow what “${props.card}” needs?`}
      onClose={props.onCancel}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button type="button" className="btn" onClick={props.onWithout}>
            Add without allowing
          </button>
          <button type="button" className="btn btn-primary" onClick={props.onAllow}>
            Allow and add
          </button>
        </>
      }
    >
      <p>This is a setting of the whole flow, so every step in it will be able to:</p>
      <ul className="my-2 grid gap-1">
        {needed.map(({ group, label, hint }) => (
          <li key={group}>
            <strong>{label}.</strong> {hint}
          </li>
        ))}
      </ul>
      <p className="hint">You can turn it off again under Run Settings.</p>
    </Dialog>
  );
}
