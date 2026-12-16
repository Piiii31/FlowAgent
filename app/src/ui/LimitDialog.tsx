import { useState } from "react";
import type { AccountView, LimitAnswer } from "../api";
import { money } from "../flow/form";
import { RAISE_CHOICES, resetWords, spendWords, waitingWords, type LimitPause } from "../flow/limits";
import { MODELS } from "../flow/models";
import { cheaperThan } from "../flow/spending";
import { Dialog } from "./Dialog";
import { Field } from "./fields";

interface Props {
  pause: LimitPause;
  accounts: AccountView[];
  /** Seconds since 1970. */
  now: number;
  onChoose: (answer: LimitAnswer) => void;
}

/**
 * A step ran into the limit of its account, or of the money it may spend. Nothing
 * it did is lost, so the person may go on another way, or stop.
 */
export function LimitDialog(props: Props) {
  return props.pause.spend ? <SpendingDialog {...props} /> : <AccountDialog {...props} />;
}

/** The step has used the money it was allowed: allow more, or carry on cheaper. */
function SpendingDialog({ pause, onChoose }: Props) {
  const [model, setModel] = useState("");
  const cheaper = cheaperThan(pause.model);
  return (
    <Dialog
      title={`${pause.node} reached its spending limit`}
      actions={
        <button type="button" className="btn btn-danger" onClick={() => onChoose({ kind: "stop" })}>
          Stop for now
        </button>
      }
    >
      <p className="selectable mb-2">
        Nothing is lost. The steps that finished, and what this step has done so far, are kept.
      </p>
      <p className="selectable mb-2">{spendWords(pause.spend!)}</p>
      <p className="hint selectable mb-3">{pause.reason}</p>

      <fieldset className="limit-switch">
        <legend>Allow it to spend more</legend>
        {cheaper.length > 0 && (
          <Field label="Carry on with a cheaper model">
            <select className="field" value={model} onChange={(e) => setModel(e.target.value)}>
              <option value="">Keep the same model{pause.model ? ` (${nameOf(pause.model)})` : ""}</option>
              {cheaper.map((choice) => (
                <option key={choice.id} value={choice.id}>
                  {choice.name}
                </option>
              ))}
            </select>
          </Field>
        )}
        <div className="limit-raise">
          {RAISE_CHOICES.map((usd) => (
            <button
              key={usd}
              type="button"
              className="btn"
              onClick={() => onChoose({ kind: "raise", usd, model: model || null })}
            >
              Allow {money(usd)} more
            </button>
          ))}
        </div>
      </fieldset>
    </Dialog>
  );
}

function AccountDialog(props: Props) {
  const { pause, accounts, now, onChoose } = props;
  const [account, setAccount] = useState("");
  const [model, setModel] = useState("");
  const waiting = pause.until !== null;
  const others = accounts.length > 1;
  const names = MODELS.filter((choice) => choice.group === "newest");

  return (
    <Dialog
      title={`${pause.node} reached Claude's limit`}
      actions={
        <>
          <button type="button" className="btn btn-danger" onClick={() => onChoose({ kind: "stop" })}>
            Stop for now
          </button>
          <button type="button" className="btn" onClick={() => onChoose({ kind: "now" })}>
            Try again now
          </button>
          {!waiting && (
            <button type="button" className="btn btn-primary" onClick={() => onChoose({ kind: "wait" })}>
              Wait and carry on
            </button>
          )}
        </>
      }
    >
      <p className="selectable mb-2">
        Nothing is lost. The steps that finished, and what this step has done so far, are kept.
      </p>
      <p className="selectable mb-2">
        {waiting ? waitingWords(pause.until!, now) : resetWords(pause.resetsAt, now)}
      </p>
      <p className="hint selectable mb-3">{pause.reason}</p>

      <fieldset className="limit-switch">
        <legend>Carry on another way</legend>
        {others ? (
          <Field label="Account">
            <select className="field" value={account} onChange={(e) => setAccount(e.target.value)}>
              <option value="">Keep the same account</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>
          </Field>
        ) : (
          <p className="hint">
            To carry on as another Claude account, add one in Settings. It will be offered here next
            time.
          </p>
        )}
        <Field label="Model">
          <select className="field" value={model} onChange={(e) => setModel(e.target.value)}>
            <option value="">Keep the same model{pause.model ? ` (${nameOf(pause.model)})` : ""}</option>
            {names.map((choice) => (
              <option key={choice.id} value={choice.id}>
                {choice.name}
              </option>
            ))}
          </select>
        </Field>
        <button
          type="button"
          className="btn mt-1"
          disabled={!account && !model}
          onClick={() => onChoose({ kind: "switch", account: account || null, model: model || null })}
        >
          Switch and carry on
        </button>
      </fieldset>
    </Dialog>
  );
}

const nameOf = (id: string) => MODELS.find((choice) => choice.id === id)?.name ?? id;
