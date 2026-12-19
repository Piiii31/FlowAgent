import { Menu as Base } from "@base-ui/react/menu";
import type { ReactElement, ReactNode } from "react";
import { useLayer } from "./layer";

export interface MenuEntry {
  label: string;
  icon?: ReactNode;
  /** The keys that do the same thing, shown beside the name. */
  keys?: string;
  /** Said quietly under the name. */
  hint?: string;
  /** Tells apart two entries with one name. */
  id?: string;
  disabled?: boolean;
  /** A line that says something and cannot be pressed: read like the rest. */
  head?: boolean;
  run: () => void;
}

interface Props {
  /** The button that opens the menu. */
  trigger: ReactElement;
  /** `null` draws a divider. */
  entries: (MenuEntry | null)[];
}

/** The lines of a menu, as a menu draws them: in a button's menu and in the menu bar. */
export function MenuLines({ entries }: { entries: (MenuEntry | null)[] }) {
  return (
    <>
      {entries.map((entry, at) =>
        entry ? (
          <Base.Item
            key={entry.id ?? entry.label}
            className="menu-item"
            disabled={entry.disabled || entry.head}
            data-head={entry.head || undefined}
            onClick={entry.run}
          >
            <span className="menu-icon">{entry.icon}</span>
            {entry.hint ? (
              <span className="menu-words">
                {entry.label}
                <span className="hint">{entry.hint}</span>
              </span>
            ) : (
              entry.label
            )}
            {entry.keys && <kbd>{entry.keys}</kbd>}
          </Base.Item>
        ) : (
          <Base.Separator key={`line-${at}`} className="menu-line" />
        ),
      )}
    </>
  );
}

export function Menu({ trigger, entries }: Props) {
  const layer = useLayer();
  return (
    <Base.Root>
      <Base.Trigger render={trigger} />
      <Base.Portal container={layer.container}>
        <Base.Positioner sideOffset={4} align="start" className="layer" positionMethod={layer.positionMethod}>
          <Base.Popup className="menu">
            <MenuLines entries={entries} />
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
