import type { AppInfo, Built, Offer } from "../api";
import { ago, money } from "./form";

/** What the list says under an app. `now` is in milliseconds. */
export const appLine = (app: AppInfo, now: number) =>
  `Version ${app.version}, changed ${ago(app.changed, now)}${app.received ? ", from someone else" : ""}`;

const listed = (before: string, names: string[]) => (names.length ? `${before} ${names.join(", ")}.` : "");

/** What a finished build says: Claude's own words, what is new, and what it came to. */
export const builtText = (built: Pick<Built, "summary" | "costUsd" | "newFiles" | "newSites" | "newActions">) =>
  [
    built.summary,
    listed("It asks to reach", built.newSites),
    listed("New files:", built.newFiles),
    listed("New actions for flows:", built.newActions),
    built.costUsd > 0 ? `It cost ${money(built.costUsd)}.` : "",
  ]
    .filter(Boolean)
    .join(" ");

/** The sites an app wants that it has not been allowed to reach. */
export const waitingSites = (app: AppInfo) => app.sites.filter((site) => !app.allowedSites.includes(site));

/** What the list says about the internet, for an app that asks for it. */
export function sitesLine(app: AppInfo) {
  if (app.sites.length === 0) return "";
  const waiting = waitingSites(app).join(", ");
  if (app.allowedSites.length === 0) return `Offline. It asks to reach ${waiting}.`;
  const can = `Can reach ${app.allowedSites.join(", ")}.`;
  return waiting ? `${can} It also asks for ${waiting}.` : can;
}

/** One question, by what it asks: it is put again only when the app wants more. */
export const siteQuestion = (app: AppInfo) => `${app.id} ${waitingSites(app).join(" ")}`;

/** The letter on an app's tile. */
export const appLetter = (name: string) => Array.from(name.trim())[0]?.toUpperCase() ?? "?";

export const togglePin = (pinned: string[], id: string) =>
  pinned.includes(id) ? pinned.filter((one) => one !== id) : [...pinned, id];

/** The pinned apps that are still there, in the order they were pinned. */
export const pinnedApps = (apps: AppInfo[], pinned: string[]) =>
  pinned.flatMap((id) => apps.find((app) => app.id === id) ?? []);

const LINES_SHOWN = 4;

/** What Claude said it is doing, with `line` added; only the last few stay. */
export const addLine = (lines: string[], line: string) =>
  lines.at(-1) === line ? lines : [...lines, line].slice(-LINES_SHOWN);

export interface OfferWords {
  title: string;
  /** What it means, a paragraph each. */
  lines: string[];
  /** What the file can be used for, unless there is nothing to do with it. */
  take: { choice: "add" | "replace"; label: string } | null;
  /** Whether Claude may be asked to put both together. */
  combine: boolean;
  /** The button that leaves things as they are. */
  no: string;
}

/** What is asked of the person about an app in a file. */
export function offerWords(offer: Offer): OfferWords {
  const yours = offer.yours?.name ?? offer.name;
  const notUsed = offer.hasData ? "The data in the file is not used: yours stays." : "";
  const reaches = offer.sites.length
    ? `It asks to reach ${offer.sites.join(", ")} on the internet. Nothing is sent there unless you say yes.`
    : "";
  const words = (
    title: string,
    lines: string[],
    take: OfferWords["take"],
    no: string,
    combine = false,
  ): OfferWords => ({ title, lines: lines.filter(Boolean), take, no, combine });
  const replace = (label: string) => ({ choice: "replace" as const, label });

  switch (offer.relation) {
    case "new":
      return words(
        `Add ${offer.name}?`,
        [
          "Someone else made this. Nothing in it runs until you open it, and it cannot reach FlowAgent or your files.",
          offer.hasData ? "It comes with the data they saved." : "",
          reaches,
        ],
        { choice: "add", label: "Add it" },
        "Cancel",
      );
    case "same":
      return words(`You already have ${yours}`, ["This is exactly the version you have."], null, "Close");
    case "update":
      return words(
        `Update ${yours}?`,
        [
          "This version was made from yours.",
          "What you saved in it stays. The version you have now is kept, so you can go back.",
          reaches,
          notUsed,
        ],
        replace("Update"),
        "Cancel",
      );
    case "older":
      return words(
        `You already have a newer ${yours}`,
        [
          "The one you have was made from this one. Taking this one undoes those changes. What you saved stays, and you can go back.",
          reaches,
          notUsed,
        ],
        replace("Take this one"),
        "Keep mine",
      );
    case "diverged":
      return words(
        `You both changed ${yours}`,
        [
          "Taking theirs sets your changes aside, and Go back brings them back. What you saved stays either way.",
          offer.canCombine
            ? "Claude can also put both together. That costs money, like any change."
            : "They cannot be put together: there is no version here that you both started from.",
          reaches,
          notUsed,
        ],
        replace("Take theirs"),
        "Keep mine",
        offer.canCombine,
      );
  }
}

const sizeOf = (bytes: number) =>
  bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

/** What is in the file, or what it would change in the app that is there. */
export function fileLines(offer: Offer): string[] {
  if (offer.relation === "new") {
    const count = offer.files.length === 1 ? "1 file" : `${offer.files.length} files`;
    return [`${count}, ${sizeOf(offer.bytes)}`];
  }
  const lists: [string, string[]][] = [
    ["Changed", offer.changed],
    ["New", offer.added],
    ["Gone", offer.removed],
  ];
  return lists.flatMap(([word, names]) => (names.length ? [`${word}: ${names.join(", ")}`] : []));
}
