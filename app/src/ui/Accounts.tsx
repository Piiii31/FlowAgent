import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api } from "../api";
import { CircleAlert, CircleCheck, CircleDashed, ExternalLink, Plus, X } from "./icons";
import { showToast } from "./kit/toasts";

export type AccountState = "checking" | "ready" | "signedOut" | "missing" | "waiting";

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
  signedOut: "Not signed in yet",
  missing: "Claude Code was not found. Set it up first.",
  waiting: "Waiting for you to finish in your browser…",
};
const ICONS = {
  checking: CircleDashed,
  ready: CircleCheck,
  signedOut: CircleAlert,
  missing: CircleAlert,
  waiting: CircleDashed,
};

/** Names to add in one press. */
const SUGGESTED = ["Work", "Personal", "Team"];

/**
 * The accounts and what can be done with each. A name is added and signed in to in one
 * press: a suggested name, or one typed. It asks for nothing itself.
 */
export function AccountList(props: {
  accounts: AccountRow[];
  /** Adds the account and opens the browser to sign in to it. */
  onAdd: (name: string) => void;
  onSignIn: (id: string) => void;
  /** Looks at one account now, without waiting for the next check. */
  onCheck?: (id: string) => void;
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
  const used = props.accounts.map((a) => a.name.trim().toLowerCase());
  const suggestions = SUGGESTED.filter((one) => !used.includes(one.toLowerCase()));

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
                  className="btn btn-small btn-primary"
                  aria-label={`Sign in to ${a.name}`}
                  onClick={() => props.onSignIn(a.id)}
                >
                  <ExternalLink size={15} aria-hidden="true" /> Sign in
                </button>
              )}
              {a.state === "waiting" && (
                <button
                  type="button"
                  className="btn btn-small"
                  aria-label={`I have finished signing in to ${a.name}`}
                  onClick={() => (props.onCheck ?? props.onRefresh)(a.id)}
                >
                  <CircleCheck size={15} aria-hidden="true" /> I have finished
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

      <div className="account-add">
        <p className="account-add-title">Add another Claude account</p>
        <p className="hint">
          When one account reaches its limit, a step can carry on as another. Pick a name and your
          browser opens to sign in.
        </p>
        {suggestions.length > 0 && (
          <div className="account-names" role="group" aria-label="Names to add in one press">
            {suggestions.map((one) => (
              <button key={one} type="button" className="chip" onClick={() => props.onAdd(one)}>
                <Plus size={14} aria-hidden="true" /> Add {one}
              </button>
            ))}
          </div>
        )}
        <form className="row" onSubmit={add}>
          <input
            className="field grow basis-48"
            aria-label="Name of the new account"
            placeholder="Or type a name"
            value={name}
            maxLength={40}
            onChange={(e) => setName(e.target.value)}
          />
          <button type="submit" className="btn btn-primary" disabled={!name.trim()}>
            <ExternalLink size={15} aria-hidden="true" /> Add and sign in
          </button>
          <button type="button" className="btn btn-small btn-quiet" onClick={props.onRefresh}>
            Check again
          </button>
        </form>
      </div>
      <p className="hint">
        Each account stays under its own provider&rsquo;s terms of use, so use only accounts that are
        yours.
      </p>
    </div>
  );
}

const fromStatus = (state: string): AccountState =>
  state === "ready" ? "ready" : state === "notFound" ? "missing" : "signedOut";

/** How often a sign-in that was started is looked at, and how long it is waited for. */
const EVERY_MS = 3000;
const GIVE_UP_MS = 3 * 60 * 1000;

/** The accounts of this computer, asked about when the page opens. */
export function Accounts() {
  const [rows, setRows] = useState<AccountRow[]>([]);
  /** The accounts being signed in to in the browser, and when each began. */
  const [waiting, setWaiting] = useState<Record<string, number>>({});

  const say = (e: unknown) => showToast({ kind: "error", text: String(e) });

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

  const stopWaiting = (id: string) =>
    setWaiting((now) => Object.fromEntries(Object.entries(now).filter(([key]) => key !== id)));

  /** Looks at one account; `loud` says so when it is still not signed in. */
  const check = useCallback((id: string, name: string, loud: boolean) => {
    api.accountCheck(id).then(
      (status) => {
        const state = fromStatus(status.state);
        if (state === "ready") {
          setRows((now) => now.map((r) => (r.id === id ? { ...r, state } : r)));
          stopWaiting(id);
          showToast({ kind: "done", text: `Signed in to ${name}.` });
        } else if (loud) {
          showToast({ kind: "info", text: `${name} is not signed in yet. Finish in your browser, then try again.` });
        }
      },
      () => {},
    );
  }, []);

  // While a sign-in is open in the browser, look every few seconds, and stop after a while.
  useEffect(() => {
    const ids = Object.keys(waiting);
    if (ids.length === 0) return;
    const timer = setInterval(() => {
      const now = Date.now();
      for (const id of ids) {
        const name = rows.find((r) => r.id === id)?.name ?? "the account";
        if (now - waiting[id]! > GIVE_UP_MS) {
          stopWaiting(id);
          showToast({ kind: "info", text: `Signing in to ${name} did not finish. Press Sign in to try again.` });
        } else {
          check(id, name, false);
        }
      }
    }, EVERY_MS);
    return () => clearInterval(timer);
  }, [waiting, rows, check]);

  const startSignIn = (id: string) =>
    api.accountSignIn(id).then(() => {
      setWaiting((now) => ({ ...now, [id]: Date.now() }));
      showToast({ kind: "info", text: "Your browser is opening. Finish signing in there; this page notices." });
    });

  const shown = rows.map((r) => (waiting[r.id] !== undefined && r.state !== "ready" ? { ...r, state: "waiting" as const } : r));
  return (
    <AccountList
      accounts={shown}
      onRefresh={() => void load()}
      onCheck={(id) => check(id, rows.find((r) => r.id === id)?.name ?? "the account", true)}
      onAdd={(name) =>
        api
          .accountAdd(name)
          .then(async (added) => {
            await load();
            await startSignIn(added.id);
          })
          .catch(say)
      }
      onRemove={(id) =>
        api
          .accountRemove(id)
          .then(() => (stopWaiting(id), load()))
          .catch(say)
      }
      onSignIn={(id) => startSignIn(id).catch(say)}
    />
  );
}
