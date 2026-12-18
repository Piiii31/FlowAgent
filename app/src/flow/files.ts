// How a flow's questions about files are asked: dropped or chosen, not typed.

import type { InputKind } from "./types";

const IMAGES = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif", "heic", "tif", "tiff"];

/** True for the questions answered with something on this computer. */
export const isLocal = (kind: InputKind) =>
  kind === "path" || kind === "file" || kind === "image" || kind === "pdf" || kind === "folder";

/** The last part of a path, whichever way its slashes lean. */
export const fileName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

const extension = (path: string) => {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
};

/**
 * Whether something dropped fits the question. A folder has no way to be told from a
 * file by its name, so an input that wants one takes what it is given; the picker
 * is where that is kept straight.
 */
export function fits(kind: InputKind, path: string): boolean {
  if (kind === "image") return IMAGES.includes(extension(path));
  if (kind === "pdf") return extension(path) === "pdf";
  return true;
}

/** What the drop box says, in the words of the question. */
export function dropWords(kind: InputKind): { title: string; button: string } {
  switch (kind) {
    case "image":
      return { title: "Drop a picture here", button: "Choose a picture" };
    case "pdf":
      return { title: "Drop a PDF here", button: "Choose a PDF" };
    case "folder":
      return { title: "Drop a folder here", button: "Choose a folder" };
    case "file":
      return { title: "Drop a file here", button: "Choose a file" };
    default:
      return { title: "Drop a file or folder here", button: "Choose a file" };
  }
}

/** The options for the system's file chooser. */
export function chooser(kind: InputKind): {
  directory?: boolean;
  filters?: { name: string; extensions: string[] }[];
} {
  if (kind === "folder") return { directory: true };
  if (kind === "image") return { filters: [{ name: "Pictures", extensions: IMAGES }] };
  if (kind === "pdf") return { filters: [{ name: "PDF", extensions: ["pdf"] }] };
  return {};
}

interface Question {
  name: string;
  kind: InputKind;
}

/**
 * Which question a drop answers. The one the file was dropped on, when it fits; else
 * the first local question still without an answer that fits; else the first that fits.
 */
export function dropTarget(
  inputs: Question[],
  values: Record<string, string>,
  path: string,
  over?: string | null,
): string | null {
  const local = inputs.filter((input) => isLocal(input.kind) && fits(input.kind, path));
  const hovered = local.find((input) => input.name === over);
  if (hovered) return hovered.name;
  const empty = local.find((input) => !values[input.name]?.trim());
  return (empty ?? local[0])?.name ?? null;
}
