import { useRef } from "react";
import { nudged, type Limits } from "../flow/dock";

interface Props {
  /** What the panel measures now. */
  width: number;
  limits: Limits;
  /** `null` goes back to the usual width. */
  onWidth: (width: number | null) => void;
  onDragging: (dragging: boolean) => void;
}

/** The left edge of the panel at the right, to drag it wider or narrower. */
export function PanelEdge({ width, limits, onWidth, onDragging }: Props) {
  const from = useRef<{ x: number; width: number } | null>(null);
  const end = () => {
    if (!from.current) return;
    from.current = null;
    onDragging(false);
  };

  return (
    <div
      className="panel-edge"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize the side panel"
      aria-valuemin={limits.min}
      aria-valuemax={limits.max}
      aria-valuenow={Math.round(width)}
      title="Drag to resize. Double-click for the usual width."
      tabIndex={0}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = { x: e.clientX, width };
        onDragging(true);
      }}
      onPointerMove={(e) => {
        const start = from.current;
        if (!start) return;
        const wanted = start.width + start.x - e.clientX;
        onWidth(Math.min(limits.max, Math.max(limits.min, wanted)));
      }}
      onPointerUp={end}
      onLostPointerCapture={end}
      onDoubleClick={() => onWidth(null)}
      onKeyDown={(e) => {
        const next = nudged(width, e.key, limits);
        if (next === null) return;
        e.preventDefault();
        onWidth(next);
      }}
    />
  );
}
