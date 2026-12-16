import { useEffect, useId, useState, type FormEvent } from "react";
import { api, type ModelTested, type ProviderStatus } from "../api";
import { describeProvider, INSTALL, PROVIDER_GROUPS, readiness, SIGN_IN_WITH, toolWords } from "../flow/providerState";
import { joinModel, type ProviderId, type ProviderInfo } from "../flow/providers";
import type { Settings } from "../flow/settings";
import { ProviderArt } from "./brand";
import { CircleAlert, CircleCheck, CircleDashed, KeyRound, LoaderCircle, Play, Search, Trash2, X } from "./icons";
import { showToast } from "./kit/toasts";

export interface CardActions {
  onSaveKey: (key: string) => Promise<void>;
  onClearKey: () => Promise<void>;
  /** `null` goes back to the usual address. Answers with the address now in use. */
  onSaveAddress: (address: string | null) => Promise<string>;
  onFindModels: () => Promise<void>;
  onTest: (model: string) => Promise<ModelTested>;
  /** Makes this the model a new step starts with. */
  onUse: (model: string) => void;
}

const STATE_ICON = { good: CircleCheck, warn: CircleAlert, idle: CircleDashed } as const;

/** One provider, opened: whether it can be used, and what is missing. */
export function ProviderCard(props: {
  info: ProviderInfo;
  onClose?: () => void;
  status: ProviderStatus | undefined;
  /** The models looked up on this provider before. */
  models: string[];
  /** The model a new step starts with, to say that this is it. */
  defaultModel: string | null;
  actions: CardActions;
}) {
  const { info, status, actions } = props;
  const id = useId();
  const state = readiness(info, status);
  const StateIcon = STATE_ICON[state.tone];
  const program = info.reach === "program";

  const [key, setKey] = useState("");
  const [address, setAddress] = useState(status?.address ?? "");
  const [model, setModel] = useState("");
  const [busy, setBusy] = useState<"key" | "address" | "models" | "test" | null>(null);
  const [tested, setTested] = useState<ModelTested | string | null>(null);

  // The address arrives after the first look at the provider.
  useEffect(() => {
    setAddress(status?.address ?? "");
  }, [status?.address]);

  const run = async (what: NonNullable<typeof busy>, work: () => Promise<void>) => {
    setBusy(what);
    try {
      await work();
    } catch (error) {
      showToast({ kind: "error", text: String(error) });
    } finally {
      setBusy(null);
    }
  };

  const saveKey = (event: FormEvent) => {
    event.preventDefault();
    void run("key", async () => {
      await actions.onSaveKey(key);
      setKey("");
    });
  };

  const test = () => {
    setTested(null);
    setBusy("test");
    actions
      .onTest(model)
      .then(setTested, (error) => setTested(String(error)))
      .finally(() => setBusy(null));
  };

  const full = joinModel(info.id, model);
  const chosen = model.trim() !== "" && props.defaultModel === full;
  const result = typeof tested === "object" && tested ? toolWords(tested.tools) : null;

  return (
    <section className="provider" data-state={state.tone} aria-label={info.label}>
      <header className="provider-head">
        <ProviderArt provider={info.id} />
        <span className="grow">
          <strong>{info.label}</strong>
          <span className="hint block">{describeProvider(info)}.</span>
        </span>
        <span className="pstate" data-tone={state.tone}>
          <StateIcon size={15} aria-hidden="true" />
          {state.word}
        </span>
        {props.onClose && (
          <button type="button" className="icon-btn" title="Close" aria-label={`Close ${info.label}`} onClick={props.onClose}>
            <X size={15} aria-hidden="true" />
          </button>
        )}
      </header>

      {program ? (
        <div className="provider-body">
          {status?.installed === false && (
            <p>
              Install it with <code className="selectable">{INSTALL[info.id]}</code>, then run{" "}
              <code>{SIGN_IN_WITH[info.id]}</code> once in a terminal to sign in.
            </p>
          )}
          {status?.installed && status.signedIn === false && (
            <p>
              Run <code>{SIGN_IN_WITH[info.id]}</code> once in a terminal and sign in. FlowAgent never sees your
              password.
            </p>
          )}
          <p className="hint">
            Steps use its own choice of model. To pick one, write{" "}
            <code>
              {info.id}:{info.example}
            </code>
            .
          </p>
        </div>
      ) : (
        <div className="provider-body">
          {(info.needsKey || status?.hasKey) && (
            <div className="provider-field">
              <label htmlFor={`${id}-key`}>
                <KeyRound size={14} aria-hidden="true" /> API key
              </label>
              {status?.hasKey && (
                <p className="hint">
                  {status.keySource === "environment"
                    ? "Using the key already set on this computer."
                    : "Key saved in this computer’s keychain. It is never shown again."}
                </p>
              )}
              <form className="row" onSubmit={saveKey}>
                <input
                  id={`${id}-key`}
                  className="field grow basis-48"
                  type="password"
                  autoComplete="off"
                  spellCheck={false}
                  placeholder={status?.hasKey ? "Paste a new key to replace it" : "Paste your key"}
                  value={key}
                  onChange={(e) => setKey(e.target.value)}
                />
                <button type="submit" className="btn btn-small" disabled={!key.trim() || busy === "key"}>
                  Save key
                </button>
                {status?.keySource === "saved" && (
                  <button
                    type="button"
                    className="btn btn-small"
                    aria-label={`Remove the ${info.label} key`}
                    disabled={busy === "key"}
                    onClick={() => void run("key", actions.onClearKey)}
                  >
                    <Trash2 size={14} aria-hidden="true" /> Remove
                  </button>
                )}
              </form>
            </div>
          )}

          <div className="provider-field">
            <label htmlFor={`${id}-address`}>Address</label>
            <form
              className="row"
              onSubmit={(event) => {
                event.preventDefault();
                void run("address", async () => setAddress(await actions.onSaveAddress(address)));
              }}
            >
              <input
                id={`${id}-address`}
                className="field grow basis-48 mono"
                spellCheck={false}
                value={address}
                onChange={(e) => setAddress(e.target.value)}
              />
              <button
                type="submit"
                className="btn btn-small"
                disabled={busy === "address" || !address.trim() || address === status?.address}
              >
                Save address
              </button>
              {status?.customAddress && (
                <button
                  type="button"
                  className="btn btn-small"
                  disabled={busy === "address"}
                  onClick={() => void run("address", async () => setAddress(await actions.onSaveAddress(null)))}
                >
                  Use the usual one
                </button>
              )}
            </form>
          </div>

          <div className="provider-field">
            <label htmlFor={`${id}-model`}>Model</label>
            <div className="row">
              <input
                id={`${id}-model`}
                className="field grow basis-48"
                list={`${id}-models`}
                spellCheck={false}
                placeholder={`Such as ${info.example}`}
                value={model}
                onChange={(e) => {
                  setModel(e.target.value);
                  setTested(null);
                }}
              />
              <datalist id={`${id}-models`}>
                {props.models.map((name) => (
                  <option key={name} value={name} />
                ))}
              </datalist>
              <button
                type="button"
                className="btn btn-small"
                disabled={busy === "models" || (info.needsKey && !status?.hasKey)}
                onClick={() => void run("models", actions.onFindModels)}
              >
                {busy === "models" ? (
                  <LoaderCircle size={14} className="turning" aria-hidden="true" />
                ) : (
                  <Search size={14} aria-hidden="true" />
                )}{" "}
                Find models
              </button>
              <button
                type="button"
                className="btn btn-small"
                disabled={!model.trim() || busy === "test" || (info.needsKey && !status?.hasKey)}
                onClick={test}
              >
                {busy === "test" ? (
                  <LoaderCircle size={14} className="turning" aria-hidden="true" />
                ) : (
                  <Play size={14} aria-hidden="true" />
                )}{" "}
                Test this model
              </button>
              <button
                type="button"
                className="btn btn-small"
                disabled={!model.trim() || chosen}
                onClick={() => actions.onUse(full)}
              >
                {chosen ? "Used for new steps" : "Use for new steps"}
              </button>
            </div>
            {props.models.length > 0 && (
              <p className="hint">{props.models.length} models found. Pick one from the list in the box.</p>
            )}
            <div role="status" aria-live="polite">
              {typeof tested === "string" && (
                <p className="provider-result" data-good="false">
                  <CircleAlert size={15} aria-hidden="true" /> {tested}
                </p>
              )}
              {result && typeof tested === "object" && tested && (
                <p className="provider-result" data-good={result.good}>
                  {result.good ? (
                    <CircleCheck size={15} aria-hidden="true" />
                  ) : (
                    <CircleAlert size={15} aria-hidden="true" />
                  )}{" "}
                  {result.text} <span className="hint">({(tested.millis / 1000).toFixed(1)} s)</span>
                </p>
              )}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

/**
 * Every provider other than Claude, which has its own section: a tile with a
 * logo and one word on how ready it is, in three groups. Choosing a tile opens
 * that provider under its group; only one is open at a time.
 */
export function ProviderList(props: {
  statuses: ProviderStatus[] | null;
  models: Record<string, string[]>;
  defaultModel: string | null;
  actions: (info: ProviderInfo) => CardActions;
  /** The provider shown open at first. */
  open?: ProviderId | null;
}) {
  const [picked, setPicked] = useState<ProviderId | null>(props.open ?? null);
  const opened = PROVIDER_GROUPS.flatMap((group) => group.members).find((info) => info.id === picked);

  return (
    <div className="provider-groups">
      {PROVIDER_GROUPS.map((group) => (
        <section key={group.id} aria-labelledby={`providers-${group.id}`}>
          <h3 id={`providers-${group.id}`} className="provider-group-title">
            {group.title} <span className="hint">{group.about}</span>
          </h3>
          <ul className="provider-tiles">
            {group.members.map((info) => {
              const state = readiness(info, props.statuses?.find((s) => s.id === info.id));
              const StateIcon = STATE_ICON[state.tone];
              return (
                <li key={info.id}>
                  <button
                    type="button"
                    className="provider-tile"
                    data-provider={info.id}
                    data-state={state.tone}
                    aria-pressed={picked === info.id}
                    onClick={() => setPicked(picked === info.id ? null : info.id)}
                  >
                    <ProviderArt provider={info.id} />
                    <span className="provider-tile-text">
                      <strong>{info.label}</strong>
                      <span className="pstate" data-tone={state.tone}>
                        <StateIcon size={13} aria-hidden="true" />
                        {state.word}
                      </span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          {/* It opens under its own group, so it is where the eyes already are. */}
          {opened && group.members.includes(opened) && (
            <ProviderCard
              key={opened.id}
              info={opened}
              status={props.statuses?.find((s) => s.id === opened.id)}
              models={props.models[opened.id] ?? []}
              defaultModel={props.defaultModel}
              actions={props.actions(opened)}
              onClose={() => setPicked(null)}
            />
          )}
        </section>
      ))}
    </div>
  );
}

const say = (error: unknown) => showToast({ kind: "error", text: String(error) });

/** The providers of this computer, asked about when the page opens. */
export function Providers(props: { settings: Settings; onChange: (patch: Partial<Settings>) => void }) {
  const { settings, onChange } = props;
  const [statuses, setStatuses] = useState<ProviderStatus[] | null>(null);

  const load = () => api.providerStatus().then(setStatuses, say);
  useEffect(() => {
    void load();
  }, []);

  const actions = (info: ProviderInfo): CardActions => ({
    onSaveKey: async (key) => {
      await api.providerKeySave(info.id, key);
      await load();
      showToast({ kind: "done", text: `${info.label} key saved.` });
    },
    onClearKey: async () => {
      await api.providerKeyClear(info.id);
      await load();
    },
    onSaveAddress: async (address) => {
      const { [info.id]: _gone, ...rest } = settings.providerAddresses;
      const kept = address === null ? null : await api.providerAddressCheck(info.id, address);
      onChange({ providerAddresses: kept === null ? rest : { ...rest, [info.id]: kept } });
      return kept ?? statuses?.find((one) => one.id === info.id)?.defaultAddress ?? "";
    },
    onFindModels: async () => {
      const found = await api.providerModels(info.id);
      onChange({ providerModels: { ...settings.providerModels, [info.id]: found } });
      showToast({
        kind: found.length ? "done" : "info",
        text: found.length ? `${found.length} models found on ${info.label}.` : `${info.label} did not list any models.`,
      });
    },
    onTest: (model) => api.providerTest(info.id, model),
    onUse: (model) => onChange({ defaultModel: model }),
  });

  // The address shown is the one chosen on this page, before the file is read again.
  const shown = statuses?.map((one) => {
    const own = settings.providerAddresses[one.id];
    return one.reach === "server"
      ? { ...one, address: own || one.defaultAddress, customAddress: Boolean(own) }
      : one;
  });

  return (
    <ProviderList
      statuses={shown ?? null}
      models={settings.providerModels}
      defaultModel={settings.defaultModel}
      actions={actions}
    />
  );
}
