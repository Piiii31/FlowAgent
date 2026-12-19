import type { Node, NodeProps } from "@xyflow/react";
import { useState } from "react";
import type { Zone } from "../flow/types";
import { Palette, Trash2 } from "../ui/icons";
import { nextTone } from "./Sticky";

export interface ZoneData extends Record<string, unknown> {
  zone: Zone;
  /** Left out while the zone cannot change. */
  edit?: {
    change: (patch: Partial<Zone>) => void;
    remove: () => void;
  };
}

export type ZoneNode = Node<ZoneData, "zone">;

/** A named area behind its steps. Only its head can be pressed, so the board under it still can. */
export function ZoneArea({ data }: NodeProps<ZoneNode>) {
  const { zone, edit } = data;
  const [naming, setNaming] = useState(false);

  return (
    <div className="zone" data-tone={zone.tone ?? "lime"}>
      <div className="zone-head nodrag nopan">
        {naming && edit ? (
          <input
            className="zone-name"
            aria-label="Zone name"
            autoFocus
            defaultValue={zone.title}
            maxLength={60}
            onBlur={(event) => {
              setNaming(false);
              const title = event.target.value.trim();
              if (title && title !== zone.title) edit.change({ title });
            }}
            onKeyDown={(event) => {
              event.stopPropagation();
              if (event.key === "Enter" || event.key === "Escape") event.currentTarget.blur();
            }}
          />
        ) : edit ? (
          <button type="button" className="zone-title" title="Rename this zone" onClick={() => setNaming(true)}>
            {zone.title}
          </button>
        ) : (
          <span className="zone-title">{zone.title}</span>
        )}
        {edit && !naming && (
          <span className="zone-tools">
            <button
              type="button"
              aria-label={`Change the colour of ${zone.title}`}
              title="Colour"
              onClick={() => edit.change({ tone: nextTone(zone.tone ?? "lime") })}
            >
              <Palette size={13} aria-hidden="true" />
            </button>
            <button type="button" aria-label={`Remove the zone ${zone.title}`} title="Remove the zone" onClick={edit.remove}>
              <Trash2 size={13} aria-hidden="true" />
            </button>
          </span>
        )}
      </div>
    </div>
  );
}
