import type { Mark } from "../flow/step";
import type { StepMode } from "../flow/types";
import { ClipboardList, Globe, ShieldCheck, Zap, type IconType } from "./icons";

/** How a step may use tools: the same names and pictures wherever it is shown. */
export const MODE_NAMES: Record<StepMode, string> = { safe: "Safe", plan: "Ask for approval", auto: "Auto" };
export const MODE_ICONS: Record<StepMode, IconType> = {
  safe: ShieldCheck,
  plan: ClipboardList,
  auto: Zap,
};
export const MODE_HINTS: Record<StepMode, string> = {
  safe: "Uses only what the flow allows.",
  plan: "Writes a plan and waits for your yes. Then it does it, using only what the flow allows.",
  auto: "Chooses its own tools. It can do more than the flow lists.",
};

export const MARKS: Record<Mark, { name: string; icon: IconType; tone: "plan" | "auto" }> = {
  plan: { name: MODE_NAMES.plan, icon: MODE_ICONS.plan, tone: "plan" },
  auto: { name: MODE_NAMES.auto, icon: MODE_ICONS.auto, tone: "auto" },
  browser: { name: "Your browser", icon: Globe, tone: "auto" },
};
