import type { Offer } from "../api";
import { fileLines, offerWords } from "../flow/apps";
import { Dialog } from "./Dialog";

/** What an app file holds, and what to do with it. Nothing happens before a yes. */
export function ReceiveDialog(props: {
  offer: Offer;
  /** Claude is building something, so it cannot be asked to combine. */
  busy: boolean;
  /** It is this app Claude is changing, so it cannot be replaced either. */
  changing: boolean;
  onTake: (choice: "add" | "replace") => void;
  onCombine: () => void;
  onClose: () => void;
}) {
  const { offer } = props;
  const words = offerWords(offer);
  // One button stands out: what most people want.
  const lead = words.combine ? "combine" : offer.relation === "new" || offer.relation === "update" ? "take" : "no";
  const look = (which: typeof lead) => (lead === which ? "btn btn-primary" : "btn");

  return (
    <Dialog
      title={words.title}
      onClose={props.onClose}
      actions={
        <>
          <button type="button" className={look("no")} onClick={props.onClose}>
            {words.no}
          </button>
          {words.take && (
            <button
              type="button"
              className={look("take")}
              disabled={props.changing}
              onClick={() => props.onTake(words.take!.choice)}
            >
              {words.take.label}
            </button>
          )}
          {words.combine && (
            <button type="button" className={look("combine")} disabled={props.busy} onClick={props.onCombine}>
              Combine with Claude
            </button>
          )}
        </>
      }
    >
      {offer.description && <p className="selectable font-semibold">{offer.description}</p>}
      {words.lines.map((line) => (
        <p key={line} className="mt-2">
          {line}
        </p>
      ))}
      {props.changing && <p className="mt-2">Claude is changing it right now. Wait until that is done.</p>}
      {fileLines(offer).map((line) => (
        <p key={line} className="hint selectable mt-1 break-words">
          {line}
        </p>
      ))}
    </Dialog>
  );
}
