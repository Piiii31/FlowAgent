// The menu at the side: short (pictures only) or open (pictures and words).
// Until the person presses the button it follows the width of the window.

export type RailChoice = "auto" | "open" | "closed";

/** Whether only the pictures show. */
export const railCompact = (choice: RailChoice, narrow: boolean): boolean =>
  choice === "closed" || (choice === "auto" && narrow);

/** What one press of the button chooses: the other way from what is on screen now. */
export const railToggled = (choice: RailChoice, narrow: boolean): RailChoice =>
  railCompact(choice, narrow) ? "open" : "closed";

/** A choice read back from storage; anything unknown follows the window. */
export const choiceFrom = (raw: string | null): RailChoice =>
  raw === "open" || raw === "closed" ? raw : "auto";
