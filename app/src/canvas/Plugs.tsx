// The connectors of a step, as round buttons under its card: whose each one is,
// whether it answers, and a button that adds another.

import type { KeyboardEvent } from "react";
import { SAYS, type ConnectorState, type Status } from "../flow/connectorStatus";
import { NameArt } from "../ui/art";
import {
  Check,
  CircleAlert,
  CircleHelp,
  KeyRound,
  LoaderCircle,
  Plus,
  RefreshCw,
  X,
  type IconType,
} from "../ui/icons";
import { Menu, type MenuEntry } from "../ui/kit/Menu";

export interface PlugsData {
  items: { name: string; config?: unknown; state?: ConnectorState }[];
  /** The flow's connectors this step does not have. */
  more: string[];
  /** Left out, like the next two, while the flow cannot change. */
  onAdd?: (name: string) => void;
  onNew?: () => void;
  onRemove?: (name: string) => void;
  /** Tries it again; one that was never approved asks first. */
  onCheck: (name: string) => void;
  onKeys: (name: string) => void;
}

const PICTURES: Record<Status, IconType> = {
  checking: LoaderCircle,
  connected: Check,
  "missing-key": KeyRound,
  "needs-auth": CircleAlert,
  failed: X,
  unchecked: CircleHelp,
  unknown: CircleHelp,
  "missing-app": CircleAlert,
};

const OWN_KEYS = ["Enter", " ", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];
const keepKeys = (event: KeyboardEvent) => {
  if (OWN_KEYS.includes(event.key)) event.stopPropagation();
};

export function Plugs({ step, plugs }: { step: string; plugs: PlugsData }) {
  const { items, more, onAdd, onNew, onRemove, onCheck, onKeys } = plugs;
  const wrong = items.filter((item) => item.state && SAYS[item.state.status].tone === "bad");
  if (items.length === 0 && !onAdd) return null;

  return (
    // The menus are drawn elsewhere on the page, but their clicks still pass through here.
    <div
      className="plugs nodrag nopan"
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      onKeyDown={keepKeys}
    >
      <div className="plug-row">
        {items.map(({ name, config, state }) => {
          const status = state?.status ?? "checking";
          const { word, tone } = SAYS[status];
          const Picture = PICTURES[status];
          const missing = state?.missing ?? [];
          const entries: (MenuEntry | null)[] = [
            {
              id: "state",
              label: `${name}: ${word}`,
              hint: missing.length > 0 ? `Needs ${missing.join(", ")}` : undefined,
              icon: <Picture size={15} aria-hidden="true" />,
              head: true,
              run: () => {},
            },
            null,
            {
              label: status === "unchecked" ? "Check it" : "Check again",
              hint: status === "unchecked" ? "This starts it on this computer" : undefined,
              icon: <RefreshCw size={15} aria-hidden="true" />,
              disabled: status === "checking",
              run: () => onCheck(name),
            },
            { label: "Keys", icon: <KeyRound size={15} aria-hidden="true" />, run: () => onKeys(name) },
            ...(onRemove
              ? [
                  {
                    label: `Remove from ${step}`,
                    icon: <X size={15} aria-hidden="true" />,
                    run: () => onRemove(name),
                  },
                ]
              : []),
          ];
          return (
            <Menu
              key={name}
              trigger={
                <button
                  type="button"
                  className="plug"
                  data-tone={tone}
                  aria-label={`Connector ${name}: ${word}`}
                  title={`${name}: ${word}`}
                >
                  <NameArt name={name} plug config={config} />
                  <span className="plug-state" data-tone={tone} data-status={status}>
                    <Picture size={10} strokeWidth={3} aria-hidden="true" />
                  </span>
                </button>
              }
              entries={entries}
            />
          );
        })}
        {onAdd && onNew && (
          <Menu
            trigger={
              <button
                type="button"
                className="plug plug-add"
                aria-label={`Add a connector to ${step}`}
                title="Add a connector"
              >
                <Plus size={13} strokeWidth={3} aria-hidden="true" />
              </button>
            }
            entries={[
              ...more.map((name) => ({ id: `add ${name}`, label: name, run: () => onAdd(name) })),
              ...(more.length > 0 ? [null] : []),
              { label: "New connector…", icon: <Plus size={15} aria-hidden="true" />, run: onNew },
            ]}
          />
        )}
      </div>
      {wrong.length > 0 && (
        <p className="plug-note">
          <CircleAlert size={12} aria-hidden="true" />
          <span>
            {wrong.length === 1
              ? `${wrong[0].name}: ${SAYS[wrong[0].state!.status].word}`
              : `${wrong.length} connectors need attention`}
          </span>
        </p>
      )}
    </div>
  );
}
