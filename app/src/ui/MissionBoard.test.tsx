import type { ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import type { MissionView, PieceView } from "../flow/mission";
import { MissionBoard } from "./MissionBoard";

// The canvas itself needs a real window to measure in: what the board hands it is what matters here.
vi.mock("../lazy", () => ({
  CanvasProvider: (props: { children: ReactNode }) => <>{props.children}</>,
  Canvas: (props: {
    graph: { nodes: { id: string }[]; edges: string[] };
    captions?: Record<string, string>;
    troubled: ReadonlySet<string>;
  }) => (
    <ul data-edges={props.graph.edges.join(",")}>
      {props.graph.nodes.map((node) => (
        <li key={node.id} data-unready={String(props.troubled.has(node.id))}>
          {props.captions?.[node.id]}
        </li>
      ))}
    </ul>
  ),
}));

const piece = (id: string, over: Partial<PieceView> = {}): PieceView => ({
  id,
  title: `Make ${id}`,
  after: [],
  state: "to_write",
  flow: null,
  job: null,
  doing: null,
  cost_usd: 0,
  error: null,
  ...over,
});

const shown = (pieces: PieceView[]) => {
  const mission: MissionView = {
    name: "Tiny web OS",
    goal: "A small desktop in a browser",
    file: "C:\\work\\missions\\tiny-web-os.md",
    budget_usd: 2,
    spent_usd: 0.25,
    pieces,
  };
  return renderToStaticMarkup(
    <MissionBoard mission={mission} grid onShare={() => {}} onOpen={() => {}} onAgain={() => {}} />,
  );
};

describe("MissionBoard", () => {
  test("shows the mission, how far it is, and every piece as it stands", () => {
    const html = shown([
      piece("files", { state: "done", flow: "build_app", cost_usd: 0.25 }),
      piece("term", { after: ["files"] }),
    ]);

    expect(html).toContain("Tiny web OS");
    expect(html).toContain("1 of 2 pieces done · $0.25 of $2.00");
    expect(html).toContain('data-edges="files -&gt; term"');
    // No card claims to be ready on its own word: the caption says how it stands.
    expect(html).toContain('<li data-unready="true">Make files · $0.25</li>');
    expect(html).toContain('<li data-unready="true">Make term · Planned</li>');
  });

  test("offers to run again only what was taken from earlier work", () => {
    expect(shown([piece("files", { state: "done" })])).not.toContain("Run again");
    const html = shown([piece("files", { state: "done", reused: true })]);
    expect(html).toContain("Make files: taken from before");
    expect(html).toContain("Run again");
  });

  test("offers the mission's file only once a piece is written into it", () => {
    expect(shown([piece("files")])).not.toContain("Open the file");
    expect(shown([piece("files", { flow: "build_app" })])).toContain("Open the file");
  });
});
