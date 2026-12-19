import { NodeResizer, type Node, type NodeProps } from "@xyflow/react";
import { useState } from "react";
import type { Note, StyleTone } from "../flow/types";
import { Palette, Pencil, Trash2 } from "../ui/icons";

export interface StickyData extends Record<string, unknown> {
  note: Note;
  /** Left out while the note cannot change. */
  edit?: {
    change: (patch: Partial<Note>) => void;
    remove: () => void;
  };
}

export type StickyNode = Node<StickyData, "sticky">;

const TONES: StyleTone[] = ["amber", "lime", "rose"];
export const nextTone = (tone: StyleTone | undefined) => TONES[(TONES.indexOf(tone ?? "amber") + 1) % TONES.length];

/** A note on the board. Its words are only ever shown as words. */
export function Sticky({ data, selected }: NodeProps<StickyNode>) {
  const { note, edit } = data;
  const [writing, setWriting] = useState(false);

  return (
    <div className="sticky" data-tone={note.tone ?? "amber"} onDoubleClick={() => edit && setWriting(true)}>
      {edit && (
        <NodeResizer
          isVisible={selected}
          minWidth={140}
          minHeight={70}
          onResizeEnd={(_, to) =>
            edit.change({
              at: [Math.round(to.x), Math.round(to.y)],
              size: [Math.round(to.width), Math.round(to.height)],
            })
          }
        />
      )}
      {writing && edit ? (
        <textarea
          className="sticky-write nodrag nowheel nopan"
          aria-label="Note"
          autoFocus
          defaultValue={note.text}
          onBlur={(event) => {
            setWriting(false);
            if (event.target.value !== note.text) edit.change({ text: event.target.value });
          }}
          onKeyDown={(event) => {
            // The canvas must not take these keys for its own.
            event.stopPropagation();
            if (event.key === "Escape") event.currentTarget.blur();
          }}
        />
      ) : (
        <p className="sticky-text">{note.text || (edit ? "Double-click to write" : "")}</p>
      )}
      {edit && !writing && (
        <div className="sticky-tools nodrag">
          <button type="button" aria-label="Write in this note" title="Write" onClick={() => setWriting(true)}>
            <Pencil size={14} aria-hidden="true" />
          </button>
          <button
            type="button"
            aria-label="Change the note's colour"
            title="Colour"
            onClick={() => edit.change({ tone: nextTone(note.tone) })}
          >
            <Palette size={14} aria-hidden="true" />
          </button>
          <button type="button" aria-label="Delete this note" title="Delete" onClick={edit.remove}>
            <Trash2 size={14} aria-hidden="true" />
          </button>
        </div>
      )}
    </div>
  );
}
