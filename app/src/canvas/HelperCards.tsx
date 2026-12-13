// The helpers a step started, under its card: each one while they work, and how
// many there were once they are done.

import type { KeyboardEvent } from "react";
import { cardsFor, helperLine, helperState, helperWords } from "../flow/helpers";
import { HELPER_PICTURES } from "../ui/helperPictures";
import type { ShownHelper } from "../ui/HelpersDialog";
import { Users } from "../ui/icons";

export interface HelpersData {
  items: ShownHelper[];
  /** Opens the list, on one helper if it was that one that was pressed. */
  onRead: (id?: string) => void;
}

const OWN_KEYS = ["Enter", " ", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];
const keepKeys = (event: KeyboardEvent) => {
  if (OWN_KEYS.includes(event.key)) event.stopPropagation();
};

export function HelperCards({ step, helpers }: { step: string; helpers: HelpersData }) {
  const { items, onRead } = helpers;
  if (items.length === 0) return null;
  const live = items.some((helper) => helper.running);
  const { cards, more } = cardsFor(items);
  const words = helperWords(items);

  return (
    // Pressing here must not also select the step or open it.
    <div
      className="helpers nodrag nopan"
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      onKeyDown={keepKeys}
    >
      {live ? (
        <>
          {cards.map((helper) => {
            const state = helperState(helper, helper.running ?? false);
            const Picture = HELPER_PICTURES[state];
            return (
              <button
                key={helper.id}
                type="button"
                className="helper"
                data-state={state}
                title={helper.task}
                onClick={() => onRead(helper.id)}
              >
                <Picture size={13} aria-hidden="true" />
                <span>
                  <span className="sr-only">Helper </span>
                  <strong>{helper.name}</strong>
                  <span>{helperLine({ ok: helper.ok, doing: helper.doing ?? "" }, helper.running ?? false)}</span>
                </span>
              </button>
            );
          })}
          {more > 0 && (
            <button type="button" className="helper-more" aria-label={`+${more} more helpers of ${step}`} onClick={() => onRead()}>
              +{more} more
            </button>
          )}
        </>
      ) : (
        <button
          type="button"
          className="helper-more"
          data-failed={items.some((helper) => helper.ok === false) || undefined}
          aria-label={`${step}: ${words}`}
          onClick={() => onRead()}
        >
          <Users size={13} aria-hidden="true" /> {words}
        </button>
      )}
    </div>
  );
}
