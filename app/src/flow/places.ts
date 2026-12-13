// Where steps were dragged to, kept on this computer for each flow file. The
// file itself stays as it is, so sharing it shares nothing about a screen.

export type Places = Map<string, { x: number; y: number }>;

const FILES = 50;
type Kept = Record<string, Record<string, { x: number; y: number }>>;

function parse(stored: string | null): Kept {
  try {
    const found: unknown = JSON.parse(stored ?? "");
    return found && typeof found === "object" && !Array.isArray(found) ? (found as Kept) : {};
  } catch {
    return {};
  }
}

export function readPlaces(stored: string | null, path: string): Places {
  const places = Object.entries(parse(stored)[path] ?? {});
  return new Map(
    places.filter(([, at]) => Number.isFinite(at?.x) && Number.isFinite(at?.y)),
  );
}

/** What to keep once `path` has these places. The file moved last is listed last. */
export function writePlaces(stored: string | null, path: string, places: Places): string {
  const { [path]: _, ...others } = parse(stored);
  const entries = Object.entries(others);
  if (places.size > 0) entries.push([path, Object.fromEntries(places)]);
  return JSON.stringify(Object.fromEntries(entries.slice(-FILES)));
}
