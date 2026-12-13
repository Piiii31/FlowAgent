import { Menu as Base } from "@base-ui/react/menu";
import type { ReactElement, ReactNode } from "react";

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

export function Menu({ trigger, entries }: Props) {
  return (
    <Base.Root>
      <Base.Trigger render={trigger} />
      <Base.Portal>
        <Base.Positioner sideOffset={4} align="start" className="layer">
          <Base.Popup className="menu">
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
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
