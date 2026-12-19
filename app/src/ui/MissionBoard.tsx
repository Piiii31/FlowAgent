import { Suspense, useMemo } from "react";
import { boardCaptions, boardGraph, boardRun, boardSummary, type MissionView } from "../flow/mission";
import { Canvas, CanvasProvider } from "../lazy";
import { FIT } from "../canvas/view";
import { Download, ExternalLink } from "./icons";

const nothing = () => {};

/** The board of the mission approved in the chat: its pieces on a canvas, as they stand. It is
 *  only looked at here: the model writes and runs the pieces. */
export function MissionBoard(props: {
  mission: MissionView;
  grid: boolean;
  /** Opens the mission's file on the Flow page. */
  onOpen: (path: string) => void;
  onShare: (path: string) => void;
  /** Asks the model to run a piece whose result was taken from earlier work. */
  onAgain: (piece: string) => void;
}) {
  const { mission } = props;
  // Laid out again only when the pieces change, not at every word of news from them.
  const shape = JSON.stringify(mission.pieces.map((p) => [p.id, p.title, p.after, p.flow]));
  const graph = useMemo(() => boardGraph(mission), [shape]); // eslint-disable-line react-hooks/exhaustive-deps
  const run = useMemo(() => boardRun(mission), [mission]);
  const captions = useMemo(() => boardCaptions(mission), [mission]);
  // Read here: they are written on the Flow page, or by the model.
  const board = useMemo(() => ({ notes: mission.notes, zones: mission.zones }), [mission.notes, mission.zones]);
  const moved = useMemo(() => new Map<string, { x: number; y: number }>(), []);
  const marked = useMemo(() => new Set<string>(), []);
  // A piece that has not started is not marked as ready by the canvas; its caption says how it stands.
  const troubled = useMemo(() => new Set(graph.nodes.map((node) => node.id)), [graph]);
  // The file is there once a piece has been written into it.
  const written = mission.pieces.some((piece) => piece.flow);

  return (
    <section className="mission-board" aria-label={`Mission ${mission.name}`}>
      <header className="mission-head">
        <div className="min-w-0">
          <h2 className="mission-name">{mission.name}</h2>
          <p className="hint" role="status">
            {boardSummary(mission)}
          </p>
        </div>
        {written && (
          <div className="flex gap-1">
            <button type="button" className="btn btn-small btn-quiet" onClick={() => props.onShare(mission.file)}>
              <Download size={14} aria-hidden="true" /> Share
            </button>
            <button type="button" className="btn btn-small btn-quiet" onClick={() => props.onOpen(mission.file)}>
              <ExternalLink size={14} aria-hidden="true" /> Open the file
            </button>
          </div>
        )}
      </header>
      {mission.pieces.some((piece) => piece.reused) && (
        <ul className="mission-reused">
          {mission.pieces
            .filter((piece) => piece.reused)
            .map((piece) => (
              <li key={piece.id}>
                <span className="hint">{piece.title || piece.id}: taken from before</span>
                <button type="button" className="btn btn-small btn-quiet" onClick={() => props.onAgain(piece.id)}>
                  Run again
                </button>
              </li>
            ))}
        </ul>
      )}
      <div className="mission-canvas canvas">
        <Suspense fallback={<div className="screen-loading" aria-busy="true" />}>
          <CanvasProvider key={shape} fitView initialFitViewOptions={FIT} initialMinZoom={0.3}>
            <Canvas
              graph={graph}
              grid={props.grid}
              selected={null}
              run={run}
              captions={captions}
              board={board}
              moved={moved}
              onMoved={nothing}
              marked={marked}
              troubled={troubled}
              arranged={0}
              selectAll={0}
              selecting={false}
              onSelect={nothing}
              onEnter={nothing}
              onConnect={nothing}
              onDelete={nothing}
            />
          </CanvasProvider>
        </Suspense>
      </div>
    </section>
  );
}
