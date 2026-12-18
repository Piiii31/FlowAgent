// What an Output step shows. It is given the words a step wrote, and says whether to show those
// words or the files they name, so a flow that makes a picture ends on the picture.

import { artifactsIn, type ArtifactKind, type Mention } from "./artifacts";
import type { OutputShow } from "./types";

export type Shown =
  | { how: "files"; files: Mention[]; note?: string }
  | { how: "words"; note?: string };

/** What each choice is called where it is picked. */
export const OUTPUT_CHOICES: { value: OutputShow; label: string; about: string }[] = [
  { value: "auto", label: "Whatever it is", about: "A file is shown as the file; anything else as words" },
  { value: "text", label: "Words", about: "Always the written answer" },
  { value: "image", label: "A picture", about: "A picture the step saved" },
  { value: "video", label: "A video", about: "A video the step saved" },
  { value: "audio", label: "A sound", about: "A sound the step saved" },
  { value: "table", label: "A table", about: "A spreadsheet file, shown as cells" },
  { value: "pdf", label: "A PDF", about: "A PDF the step saved" },
  { value: "file", label: "A file", about: "Any file the step saved" },
];

const KIND: Partial<Record<OutputShow, ArtifactKind>> = {
  image: "image",
  video: "video",
  audio: "audio",
  table: "table",
  pdf: "pdf",
};

const NAME: Partial<Record<OutputShow, string>> = {
  image: "a picture",
  video: "a video",
  audio: "a sound",
  table: "a table",
  pdf: "a PDF",
  file: "a file",
};

/** Words, or files, for what an Output step was given. */
export function whatToShow(text: string, show: OutputShow = "auto"): Shown {
  if (show === "text") return { how: "words" };
  const found = artifactsIn(text);
  if (show === "auto") return found.length > 0 ? { how: "files", files: found } : { how: "words" };
  const wanted = KIND[show];
  const exact = wanted ? found.filter((file) => file.kind === wanted) : found;
  if (exact.length > 0) return { how: "files", files: exact };
  const said = NAME[show] ?? "a file";
  if (found.length > 0) {
    return { how: "files", files: found, note: `It was asked for ${said}, and the step saved these files instead.` };
  }
  return { how: "words", note: `The step did not name ${said} it saved, so its words are shown.` };
}

/** A name that can be offered when saving: what the step said, or a plain default. */
export function savedName(name: string | undefined, fallback = "result.md"): string {
  const plain = (name ?? "").trim();
  return plain && !/[\\/:]/.test(plain) ? plain : fallback;
}
