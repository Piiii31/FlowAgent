// What a person chose for the app. Rust keeps it; this mirrors its names.

export type ThemeChoice = "system" | "light" | "dark";
export type TextSize = "small" | "normal" | "large";
export type Spacing = "comfortable" | "compact";

export interface Settings {
  theme: ThemeChoice;
  textSize: TextSize;
  spacing: Spacing;
  reduceMotion: boolean;
  canvasGrid: boolean;
  developerMode: boolean;
  welcomeDone: boolean;
  notifyWhenDone: boolean;
  /** The folder being worked in: by the chat, flow runs and skill installs. */
  defaultFolder: string | null;
  /** Folders worked in before, newest first. */
  recentFolders: string[];
  defaultModel: string | null;
  newFlowBudgetUsd: number | null;
  claudePath: string | null;
  /** Which model reads skills; null is the cheapest Claude Code offers. */
  readingModel: string | null;
  /** Runs Microsoft's TokenEconomizer with chats and runs. */
  tokenSaver: boolean;
  /** The apps shown in the side bar, by id. */
  pinnedApps: string[];
  /** The person's own rules for the apps Claude builds. */
  appInstructions: string;
}

/** The same as Rust's, for the moment before the file has been read. */
export const DEFAULTS: Settings = {
  theme: "system",
  textSize: "normal",
  spacing: "comfortable",
  reduceMotion: false,
  canvasGrid: true,
  developerMode: false,
  welcomeDone: false,
  notifyWhenDone: true,
  defaultFolder: null,
  recentFolders: [],
  defaultModel: "sonnet",
  newFlowBudgetUsd: null,
  claudePath: null,
  readingModel: null,
  tokenSaver: false,
  pinnedApps: [],
  appInstructions: "",
};

/** Works in `folder` from now on, or in none, and remembers the ones used. */
export function withFolder(settings: Settings, folder: string | null): Settings {
  const recentFolders = folder
    ? [folder, ...settings.recentFolders.filter((used) => used !== folder)].slice(0, 8)
    : settings.recentFolders;
  return { ...settings, defaultFolder: folder, recentFolders };
}

export const resolveTheme = (choice: ThemeChoice, systemDark: boolean): "light" | "dark" =>
  choice === "system" ? (systemDark ? "dark" : "light") : choice;

/** The marks on the page that the stylesheet follows. */
export const appearance = (settings: Settings, systemDark: boolean) => ({
  theme: resolveTheme(settings.theme, systemDark),
  text: settings.textSize,
  spacing: settings.spacing,
  motion: settings.reduceMotion ? "reduced" : "system",
});

/** The settings as the page last saw them, so it starts out looking right. */
export function rememberedAppearance(saved: string | null): Settings {
  try {
    const found: unknown = JSON.parse(saved ?? "");
    return typeof found === "object" && found !== null ? { ...DEFAULTS, ...found } : DEFAULTS;
  } catch {
    return DEFAULTS;
  }
}
