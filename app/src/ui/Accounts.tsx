import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api } from "../api";
import { CircleAlert, CircleCheck, CircleDashed, ExternalLink, Plus, X } from "./icons";
import { showToast } from "./kit/toasts";

export type AccountState = "checking" | "ready" | "signedOut" | "missing";

export interface AccountRow {
  id: string;
  name: string;
  /** The person's own Claude Code, which stays. */
  own: boolean;
  state: AccountState;
}

const WORDS: Record<AccountState, string> = {
  checking: "Checking…",
  ready: "Signed in",
  signedOut: "Not signed in",
  missing: "Claude Code was not found",
};
const ICONS = {
  checking: CircleDashed,
  ready: CircleCheck,
  signedOut: CircleAlert,
  missing: CircleAlert,
};

/** The accounts and what can be done with each. It asks for nothing itself. */
export function AccountList(props: {
  accounts: AccountRow[];
  onAdd: (name: string) => void;
  onSignIn: (id: string) => void;
  onRemove: (id: string) => void;
  onRefresh: () => void;
}) {
  const [name, setName] = useState("");
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    props.onAdd(name.trim());
    setName("");
  };

  return (
    <div className="accounts">
      <ul className="account-list">
        {props.accounts.map((a) => {
          const Icon = ICONS[a.state];
          return (
            <li key={a.id} className="account" data-state={a.state}>
              <Icon size={18} aria-hidden="true" />
              <span className="grow selectable">
                <strong>{a.name}</strong>
                <span className="hint block">{WORDS[a.state]}</span>
              </span>
              {a.state === "signedOut" && (
                <button
                  type="button"
                  className="btn btn-small"
                  aria-label={`Sign in to ${a.name}`}
                  onClick={() => props.onSignIn(a.id)}
                >
                  <ExternalLink size={15} aria-hidden="true" /> Sign in
                </button>
              )}
              {!a.own && (
                <button
                  type="button"
                  className="btn btn-small"
                  aria-label={`Remove ${a.name}`}
                  onClick={() => props.onRemove(a.id)}
                >
                  <X size={15} aria-hidden="true" /> Remove
                </button>
              )}
            </li>
          );
        })}
      </ul>

      <form className="row" onSubmit={add}>
        <input
          className="field grow basis-48"
          aria-label="Name of the new account"
          placeholder="A name, such as Work"
          value={name}
          maxLength={40}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit" className="btn" disabled={!name.trim()}>
          <Plus size={15} aria-hidden="true" /> Add account
        </button>
        <button type="button" className="btn btn-small" onClick={props.onRefresh}>
          Check again
        </button>
      </form>
      <p className="hint">
        When one account reaches its limit, a step can carry on as another. Sign in to each in your
        browser. Each account stays under its own provider&rsquo;s terms of use, so use only accounts
        that are yours.
      </p>
    </div>
  );
}

const fromStatus = (state: string): AccountState =>
  state === "ready" ? "ready" : state === "notFound" ? "missing" : "signedOut";

/** The accounts of this computer, asked about when the page opens. */
export function Accounts() {
  const [rows, setRows] = useState<AccountRow[]>([]);

  const load = useCallback(async () => {
    try {
      const list = await api.accountsList();
      setRows(list.map((a) => ({ ...a, state: "checking" as const })));
      for (const a of list) {
        api
          .accountCheck(a.id)
          .then((status) => {
            const state = fromStatus(status.state);
            setRows((now) => now.map((r) => (r.id === a.id ? { ...r, state } : r)));
          })
          .catch(() => {
            setRows((now) => now.map((r) => (r.id === a.id ? { ...r, state: "signedOut" } : r)));
          });
      }
    } catch (e) {
      showToast({ kind: "error", text: String(e) });
    }
  }, []);
  useEffect(() => {
    void load();
  }, [load]);

  const say = (e: unknown) => showToast({ kind: "error", text: String(e) });
  return (
    <AccountList
      accounts={rows}
      onRefresh={() => void load()}
      onAdd={(name) =>
        api
          .accountAdd(name)
          .then(() => load())
          .catch(say)
      }
      onRemove={(id) =>
        api
          .accountRemove(id)
          .then(() => load())
          .catch(say)
      }
      onSignIn={(id) =>
        api
          .accountSignIn(id)
          .then(() =>
            showToast({
              kind: "done",
              text: "Finish signing in in your browser, then press Check again.",
            }),
          )
          .catch(say)
      }
    />
  );
}
