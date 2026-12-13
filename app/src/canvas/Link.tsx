import {
  BaseEdge,
  EdgeLabelRenderer,
  getSmoothStepPath,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import type { MouseEvent } from "react";
import { Plus, X } from "../ui/icons";
import type { Point } from "./view";

export type LinkData = {
  /** Whether the pointer is on the line. */
  hot?: boolean;
  /** What the "+" on the line is called, and what it does. */
  addLabel?: string;
  onAdd?: (at: Point) => void;
  cutLabel?: string;
  onCut?: () => void;
};

export type LinkEdge = Edge<LinkData, "link">;

/** A line between two boxes, with buttons to put a step in it or to cut it. */
export function Link(props: EdgeProps<LinkEdge>) {
  const [path, x, y] = getSmoothStepPath({
    sourceX: props.sourceX,
    sourceY: props.sourceY,
    sourcePosition: props.sourcePosition,
    targetX: props.targetX,
    targetY: props.targetY,
    targetPosition: props.targetPosition,
    borderRadius: 24,
  });
  const { hot, addLabel, onAdd, cutLabel, onCut } = props.data ?? {};

  /** The click must not also choose the line under the button. */
  const press = (run: (at: Point) => void) => (event: MouseEvent<HTMLButtonElement>) => {
    event.stopPropagation();
    // The button's own place, so a key press opens the list beside it too.
    const box = event.currentTarget.getBoundingClientRect();
    run({ x: box.right, y: box.top + box.height / 2 });
  };

  return (
    <>
      <BaseEdge id={props.id} path={path} markerEnd={props.markerEnd} />
      {(onAdd || onCut) && (
        <EdgeLabelRenderer>
          <div
            className="line-tools nodrag nopan"
            data-show={hot || props.selected || undefined}
            style={{ transform: `translate(-50%, -50%) translate(${x}px, ${y}px)` }}
          >
            {onAdd && (
              <button type="button" aria-label={addLabel} title={addLabel} onClick={press(onAdd)}>
                <Plus size={13} strokeWidth={3} aria-hidden="true" />
              </button>
            )}
            {onCut && (
              <button
                type="button"
                className="cut"
                aria-label={cutLabel}
                title={cutLabel}
                onClick={press(onCut)}
              >
                <X size={13} strokeWidth={3} aria-hidden="true" />
              </button>
            )}
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  );
}
