import type { StepStyle } from "../flow/types";
import { Dialog } from "./Dialog";
import { cardLook } from "./look";

/** A flow brings step cards the person does not have yet. Nothing is added until
 *  they say so, and a card is only a name, a picture and a starting text. */
export function StepCardsDialog(props: {
  cards: [string, StepStyle][];
  onNotNow: () => void;
  onAdd: () => void;
}) {
  const many = props.cards.length;
  return (
    <Dialog
      title={`This flow adds ${many} ${many === 1 ? "step" : "steps"}`}
      onClose={props.onNotNow}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onNotNow}>
            Not now
          </button>
          <button type="button" className="btn btn-primary" onClick={props.onAdd}>
            {many === 1 ? "Add it" : "Add them"}
          </button>
        </>
      }
    >
      <p>
        The flow carries {many === 1 ? "a step card" : "step cards"} of its own. Add {many === 1 ? "it" : "them"} to your
        Add a step list to use again in other flows.
      </p>
      <ul className="my-2 grid gap-2">
        {props.cards.map(([key, card]) => {
          const look = cardLook(card);
          const Icon = look.Icon;
          return (
            <li key={key} className="preset" data-dense>
              <span className="badge" data-tone={look.tone}>
                <Icon size={18} aria-hidden="true" />
              </span>
              <span className="min-w-0">
                <span className="preset-name">{look.name}</span>
                {card.about && <span className="hint">{card.about}</span>}
              </span>
            </li>
          );
        })}
      </ul>
      <p className="hint">A card is only a name, a picture and a starting text. It runs nothing by itself.</p>
    </Dialog>
  );
}
