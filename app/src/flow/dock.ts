// The panel at the right: how wide it may be, and which part of it shows.

export type Side = "agent" | "step" | "run";

const MIN = 300;
const MAX = 720;
/** What the canvas keeps for itself. */
const CANVAS = 420;
/** How far one press of an arrow key moves the edge. */
const STEP = 16;

export interface Limits {
  min: number;
  max: number;
}

export function panelLimits(viewport: number, left: number): Limits {
  return { min: MIN, max: Math.max(MIN, Math.min(MAX, viewport - left - CANVAS)) };
}

const within = (width: number, { min, max }: Limits) => Math.min(max, Math.max(min, width));

/** `null` leaves the width to the style sheet. */
export function panelWidth(chosen: number | null, viewport: number, left: number): number | null {
  return chosen === null ? null : within(chosen, panelLimits(viewport, left));
}

export function storedPanelWidth(saved: string | null): number | null {
  const width = Number(saved);
  return saved && Number.isFinite(width) && width > 0 ? Math.round(width) : null;
}

/** The width after a key on the panel's edge, or `null` for a key that does nothing. */
export function nudged(width: number, key: string, limits: Limits): number | null {
  const to: Record<string, number> = {
    ArrowLeft: width + STEP,
    ArrowRight: width - STEP,
    Home: limits.max,
    End: limits.min,
  };
  return key in to ? within(to[key], limits) : null;
}

/** A chosen step shows its settings; letting go of it goes back to Agent. */
export function sideAfter(side: Side, selected: string | null): Side {
  if (selected) return "step";
  return side === "step" ? "agent" : side;
}
