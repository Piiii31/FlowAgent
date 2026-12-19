import { useReactFlow, useViewport, useViewportStore } from "@xyflow/react";
import {
  Check,
  CheckCheck,
  Eye,
  LayoutGrid,
  List,
  Maximize,
  Minus,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Plus,
  Redo2,
  SquareDashedMousePointer,
  SquarePen,
  Undo2,
  Workflow,
} from "../ui/icons";
import { IconButton } from "../ui/kit/IconButton";
import { Menu } from "../ui/kit/Menu";
import { FIT } from "./view";

export type Shown = "canvas" | "list";

interface Props {
  /** The flow as a drawing or as a list. */
  shown: Shown;
  onShown: (shown: Shown) => void;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
  /** Whether the dot grid is drawn. */
  grid: boolean;
  onGrid: (grid: boolean) => void;
  /** Whether steps show their model and connectors as cards under them. */
  cards: boolean;
  onCards: (cards: boolean) => void;
  /** Puts dragged steps back in their places. */
  onArrange: () => void;
  /** Adds a note at a place on the board. Left out while the flow cannot change. */
  onNote?: (at: { x: number; y: number }) => void;
  /** Whether dragging on empty space draws a box round steps. */
  selecting: boolean;
  onSelecting: (selecting: boolean) => void;
  onSelectAll: () => void;
  /** Whether the list of steps at the left is out, and the panel at the right. */
  palette: boolean;
  onPalette: () => void;
  inspector: boolean;
  onInspector: () => void;
}

/** The tools over the canvas. It needs a `ReactFlowProvider` around it. */
export function Toolbar(props: Props) {
  const { zoomIn, zoomOut, zoomTo, fitView } = useReactFlow();
  const { x, y, zoom } = useViewport();
  const width = useViewportStore((s) => s.width);
  const height = useViewportStore((s) => s.height);
  /** In the middle of what is in view, where it will be seen. */
  const addNote = () =>
    props.onNote?.({ x: Math.round((width / 2 - x) / zoom - 110), y: Math.round((height / 2 - y) / zoom - 55) });

  return (
    <div className="tools">
      <div className="tool-group">
        <IconButton
          label={props.palette ? "Hide the list of steps" : "Show the list of steps"}
          data-panel-toggle="palette"
          aria-expanded={props.palette}
          icon={
            props.palette ? (
              <PanelLeftClose size={17} aria-hidden="true" />
            ) : (
              <PanelLeftOpen size={17} aria-hidden="true" />
            )
          }
          onClick={props.onPalette}
        />
      </div>
      <div className="tool-group">
        <IconButton
          label="Undo"
          icon={<Undo2 size={17} aria-hidden="true" />}
          disabled={!props.canUndo}
          onClick={props.onUndo}
        />
        <IconButton
          label="Redo"
          icon={<Redo2 size={17} aria-hidden="true" />}
          disabled={!props.canRedo}
          onClick={props.onRedo}
        />
      </div>
      {props.shown === "canvas" && (
      <>
        <div className="tool-group">
          <IconButton
            label="Zoom out"
            icon={<Minus size={16} aria-hidden="true" />}
            onClick={() => void zoomOut()}
          />
          <button
            type="button"
            className="btn btn-small tool-zoom"
            title="Show at 100%"
            onClick={() => void zoomTo(1)}
          >
            <span className="sr-only">Zoom </span>
            {Math.round(zoom * 100)}%
          </button>
          <IconButton
            label="Zoom in"
            icon={<Plus size={16} aria-hidden="true" />}
            onClick={() => void zoomIn()}
          />
          <IconButton
            label="Fit the whole flow"
            icon={<Maximize size={16} aria-hidden="true" />}
            onClick={() => void fitView(FIT)}
          />
        </div>
        <div className="tool-group">
          <IconButton
            label={
              props.selecting
                ? "Stop selecting by dragging"
                : "Select by dragging a box over steps (or hold Shift)"
            }
            aria-pressed={props.selecting}
            icon={<SquareDashedMousePointer size={16} aria-hidden="true" />}
            onClick={() => props.onSelecting(!props.selecting)}
          />
          <IconButton
            label="Select every step (Ctrl+A)"
            icon={<CheckCheck size={16} aria-hidden="true" />}
            onClick={props.onSelectAll}
          />
          {props.onNote && (
            <IconButton
              label="Add a note"
              icon={<SquarePen size={16} aria-hidden="true" />}
              onClick={addNote}
            />
          )}
        </div>
        <div className="tool-group">
          <Menu
            trigger={
              <button type="button" className="btn btn-small">
                <Eye size={15} aria-hidden="true" /> <span className="tool-word">View</span>
              </button>
            }
            entries={[
              {
                label: props.grid ? "Hide the dots" : "Show dots",
                icon: props.grid ? <Check size={16} /> : null,
                run: () => props.onGrid(!props.grid),
              },
              {
                label: props.cards ? "Hide the model and connector cards" : "Show the model and connector cards",
                icon: props.cards ? <Check size={16} /> : null,
                run: () => props.onCards(!props.cards),
              },
              {
                label: "Arrange the steps",
                icon: <LayoutGrid size={16} />,
                run: props.onArrange,
              },
            ]}
          />
        </div>
      </>
      )}
      <div className="seg tool-group" role="radiogroup" aria-label="Show the flow as">
        {(
          [
            ["canvas", "Canvas", Workflow],
            ["list", "List", List],
          ] as const
        ).map(([value, name, Icon]) => (
          <label key={value}>
            <input
              type="radio"
              name="shown"
              value={value}
              checked={props.shown === value}
              onChange={() => props.onShown(value)}
            />
            <span>
              <Icon size={15} aria-hidden="true" /> <span className="tool-word">{name}</span>
            </span>
          </label>
        ))}
      </div>
      <div className="tool-group">
        <IconButton
          label={props.inspector ? "Close the side panel" : "Open the side panel"}
          data-panel-toggle="settings"
          aria-expanded={props.inspector}
          icon={
            props.inspector ? (
              <PanelRightClose size={17} aria-hidden="true" />
            ) : (
              <PanelRightOpen size={17} aria-hidden="true" />
            )
          }
          onClick={props.onInspector}
        />
      </div>
    </div>
  );
}
