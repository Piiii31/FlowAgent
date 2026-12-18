import { useId } from "react";
import {
  MARK_BAND,
  MARK_BOX,
  MARK_CUT,
  MARK_FULL,
  MARK_GAP,
  MARK_OVER,
} from "./mark";

const BRAND_LIME = "var(--brand-lime)";
const BRAND_ROSE = "var(--brand-rose)";

/** The parts of the mark; the same drawing sits alone in `Logo` and between the n's in `Wordmark`. */
function MarkShapes({ id }: { id: string }) {
  const m = MARK_BOX;
  const pad = MARK_BAND;
  return (
    <>
      <defs>
        <linearGradient id={`${id}g`} gradientUnits="userSpaceOnUse" x1="-100" y1="0" x2="100" y2="0">
          <stop offset=".4" stopColor={BRAND_LIME} />
          <stop offset=".6" stopColor={BRAND_ROSE} />
        </linearGradient>
        <mask
          id={`${id}m`}
          maskUnits="userSpaceOnUse"
          x={m.x - pad}
          y={m.y - pad}
          width={m.w + 2 * pad}
          height={m.h + 2 * pad}
        >
          <rect x={m.x - pad} y={m.y - pad} width={m.w + 2 * pad} height={m.h + 2 * pad} fill="#fff" />
          <path
            d={MARK_CUT}
            fill="none"
            stroke="#000"
            strokeWidth={MARK_BAND + 2 * MARK_GAP}
            strokeLinecap="butt"
          />
        </mask>
      </defs>
      <path
        d={`${MARK_FULL}Z`}
        fill="none"
        stroke={`url(#${id}g)`}
        strokeWidth={MARK_BAND}
        strokeLinejoin="round"
        mask={`url(#${id}m)`}
      />
      <path
        d={MARK_OVER}
        fill="none"
        stroke={`url(#${id}g)`}
        strokeWidth={MARK_BAND}
        strokeLinecap="butt"
        strokeLinejoin="round"
      />
    </>
  );
}

/** React ids hold colons, which do not belong in an SVG url(#...) reference. */
const safe = (id: string) => `noon-${id.replace(/[^a-zA-Z0-9]/g, "")}`;

/** The mark of Noon: a ribbon that crosses itself, lime into rose. */
export function Logo({ width = 36 }: { width?: number }) {
  const id = safe(useId());
  const { x, y, w, h } = MARK_BOX;
  return (
    <svg width={width} height={(width * h) / w} viewBox={`${x} ${y} ${w} ${h}`} aria-hidden="true">
      <MarkShapes id={id} />
    </svg>
  );
}

/** One letter n, drawn with a round stroke so that no font is needed. It is 300 wide and 400 high. */
const N_PATH = "M50 350V50M50 150A100 100 0 0 1 250 150V350";
const LETTER = 0.24;
const LETTER_W = 300 * LETTER;
const LETTER_H = 400 * LETTER;
const GAP = 14;

/** The name: n, the ribbon where the o's would be, n. The letters take the text colour. */
export function Wordmark({ height = 24 }: { height?: number }) {
  const id = safe(useId());
  const width = LETTER_W * 2 + GAP * 2 + MARK_BOX.w;
  const mid = LETTER_H / 2;
  return (
    <svg
      className="wordmark"
      width={(height * width) / LETTER_H}
      height={height}
      viewBox={`0 0 ${width} ${LETTER_H}`}
      role="img"
      aria-label="Noon"
    >
      <g transform={`scale(${LETTER})`} fill="none" stroke="currentColor" strokeWidth="100" strokeLinecap="round" strokeLinejoin="round">
        <path d={N_PATH} />
      </g>
      <g transform={`translate(${LETTER_W + GAP - MARK_BOX.x} ${mid})`}>
        <MarkShapes id={id} />
      </g>
      <g
        transform={`translate(${LETTER_W + GAP * 2 + MARK_BOX.w} 0) scale(${LETTER})`}
        fill="none"
        stroke="currentColor"
        strokeWidth="100"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d={N_PATH} />
      </g>
    </svg>
  );
}
