// The files a step says it made, found in what it wrote. A model that makes a picture, a sound or a
// table is told to save it and to end its answer with the file's path (see the `outputs` guide);
// this reads those paths so the window can show the file itself and not only its name. What is
// found is only a candidate: the Rust side reads a file only from inside the flow's folder.

export type ArtifactKind = "image" | "video" | "audio" | "pdf" | "table" | "text" | "other";

export interface Mention {
  path: string;
  kind: ArtifactKind;
}

/** What each ending is. A program or a script is not in the list, so it is never offered. */
const KINDS: Record<string, ArtifactKind> = {
  png: "image",
  jpg: "image",
  jpeg: "image",
  gif: "image",
  webp: "image",
  svg: "image",
  mp4: "video",
  m4v: "video",
  webm: "video",
  mov: "video",
  mp3: "audio",
  wav: "audio",
  ogg: "audio",
  m4a: "audio",
  flac: "audio",
  pdf: "pdf",
  csv: "table",
  tsv: "table",
  md: "text",
  txt: "text",
  json: "text",
  log: "text",
  docx: "other",
  doc: "other",
  xlsx: "other",
  xls: "other",
  pptx: "other",
  ppt: "other",
  odt: "other",
  ods: "other",
  odp: "other",
  rtf: "other",
};

/** As many as an answer shows at once. */
const MOST = 8;

export function kindOf(path: string): ArtifactKind | null {
  const ending = /\.([a-z0-9]+)$/i.exec(path.trim());
  return ending ? (KINDS[ending[1].toLowerCase()] ?? null) : null;
}

/** Starts like a path: a drive, a root, a dot, or a folder name with no space in it. */
const PATHLIKE = /^(?:[A-Za-z]:[\\/]|~?[\\/]|\.{1,2}[\\/]|[^\s\\/]+[\\/])/;
/** What a step says before the path of what it saved. */
const SAID =
  /^(?:saved to|saved as|saved at|saved in|written to|created|exported to|output|file|path|result|download)\s*:?\s*/i;

const wrapped = (text: string) => text.replace(/^(?:[-*]|\d+[.)])\s+/, "").replace(/^(?:\*\*|["'`])+|(?:\*\*|["'`])+$/g, "");

/** A known ending followed by more words: the line names a file and goes on. */
const ENDED = new RegExp(`\\.(?:${Object.keys(KINDS).join("|")})\\s`, "i");

const isAddress = (path: string) => /:\/\//.test(path) || /^(?:www\.|data:|mailto:)/i.test(path);

const SAME = (path: string) => path.replace(/\\/g, "/").replace(/^\.\//, "").toLowerCase();

/**
 * The files a step names. A path alone on a line, or after "Saved to", counts for any kind. In
 * the middle of a sentence it counts only for files that are not plain text, since an answer about
 * code mentions README.md and package.json without having made them.
 */
export function artifactsIn(text: string): Mention[] {
  const found: { at: number; path: string; strong: boolean }[] = [];

  let offset = 0;
  for (const line of text.replace(/\r\n/g, "\n").split("\n")) {
    let rest = wrapped(line.trim());
    rest = wrapped(rest.replace(SAID, "")).replace(/[.]$/, "");
    const spaced = /\s/.test(rest);
    // A path with spaces in it is one path; two paths in a sentence are not.
    const whole =
      rest !== "" &&
      rest.length <= 260 &&
      !/[<>|*?"]/.test(rest) &&
      (!spaced || ((PATHLIKE.test(rest) || SAID.test(line.trim())) && !ENDED.test(rest)));
    if (whole) found.push({ at: offset, path: rest, strong: true });

    const weak = (path: string, at: number) => found.push({ at: offset + at, path, strong: false });
    for (const link of line.matchAll(/!?\[[^\]\n]*\]\(([^)\n]+)\)/g)) {
      const target = link[1].trim();
      weak(target.startsWith("<") && target.includes(">") ? target.slice(1, target.indexOf(">")) : target.split(/\s/)[0], link.index ?? 0);
    }
    for (const code of line.matchAll(/`([^`\n]+)`/g)) weak(code[1].trim(), code.index ?? 0);
    if (!(whole && spaced)) {
      for (const token of line.matchAll(/[^\s"'<>|*?`()[\]]+/g)) weak(token[0].replace(/[.,;:!]+$/, ""), token.index ?? 0);
    }
    offset += line.length + 1;
  }

  const seen = new Set<string>();
  const out: Mention[] = [];
  for (const one of found.sort((a, b) => a.at - b.at)) {
    const kind = kindOf(one.path);
    if (!kind || isAddress(one.path) || (kind === "text" && !one.strong)) continue;
    const key = SAME(one.path);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ path: one.path, kind });
  }
  return out.slice(0, MOST);
}

/** A table written as text, cut to what a small window shows. */
export function parseTable(text: string, mostRows = 50, mostColumns = 12): { rows: string[][]; cut: boolean } {
  const body = text.replace(/\r\n/g, "\n");
  const first = body.split("\n", 1)[0] ?? "";
  const mark = first.includes("\t") && !first.includes(",") ? "\t" : ",";
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  const endCell = () => {
    row.push(cell);
    cell = "";
  };
  const endRow = () => {
    endCell();
    if (row.length > 1 || row[0] !== "") rows.push(row);
    row = [];
  };
  for (let at = 0; at < body.length; at += 1) {
    const char = body[at];
    if (quoted) {
      if (char !== '"') cell += char;
      else if (body[at + 1] === '"') {
        cell += '"';
        at += 1;
      } else quoted = false;
    } else if (char === '"' && cell === "") quoted = true;
    else if (char === mark) endCell();
    else if (char === "\n") endRow();
    else cell += char;
  }
  if (cell !== "" || row.length > 0) endRow();

  const wide = rows.some((one) => one.length > mostColumns);
  return {
    rows: rows.slice(0, mostRows).map((one) => one.slice(0, mostColumns)),
    cut: rows.length > mostRows || wide,
  };
}

/** A size in words a person reads at a glance. */
export function sizeText(bytes: number): string {
  const short = (n: number) => String(Math.round(n * 10) / 10);
  if (bytes < 1024) return `${bytes} ${bytes === 1 ? "byte" : "bytes"}`;
  if (bytes < 1024 * 1024) return `${short(bytes / 1024)} KB`;
  return `${short(bytes / (1024 * 1024))} MB`;
}
