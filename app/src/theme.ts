// Marks the page with how it should look; styles.css follows the marks.

import { appearance, rememberedAppearance, type Settings } from "./flow/settings";

const KEY = "flowagent.appearance";
const systemDark = () => window.matchMedia("(prefers-color-scheme: dark)");

export const systemIsDark = () => systemDark().matches;

export function paint(settings: Settings) {
  Object.assign(document.documentElement.dataset, appearance(settings, systemDark().matches));
  const { theme, textSize, spacing, reduceMotion } = settings;
  localStorage.setItem(KEY, JSON.stringify({ theme, textSize, spacing, reduceMotion }));
}

export const remembered = () => rememberedAppearance(localStorage.getItem(KEY));

/** Calls back when the system switches between light and dark. */
export function onSystemTheme(changed: () => void) {
  const query = systemDark();
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
}
