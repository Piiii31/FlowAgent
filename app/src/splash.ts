import { useEffect } from "react";

/** The launch screen plays its 2.2 second story once (see index.html), so it stays that long, in milliseconds. */
export const SPLASH_MIN_MS = 2200;
/** How long it takes to fade out. Keep in step with the style in index.html. */
export const SPLASH_FADE_MS = 300;

/**
 * How long to wait before taking the launch screen away, or `null` while the app is
 * not ready. Counted from when the screen first showed.
 */
export function splashDelay(o: {
  now: number;
  shownAt: number;
  ready: boolean;
  /** Someone who asked for less motion sees a still picture, and no wait. */
  reduced?: boolean;
}): number | null {
  if (!o.ready) return null;
  if (o.reduced) return 0;
  return Math.min(SPLASH_MIN_MS, Math.max(0, o.shownAt + SPLASH_MIN_MS - o.now));
}

/** Fades the launch screen out, then takes it off the page. */
export function hideSplash() {
  const splash = document.getElementById("splash");
  if (!splash || splash.classList.contains("hide")) return;
  splash.classList.add("hide");
  setTimeout(() => splash.remove(), SPLASH_FADE_MS + 50);
}

/** The moment the launch screen first painted, as the page's own clock saw it. */
const shownAt = () => performance.getEntriesByName("first-paint")[0]?.startTime ?? 0;

/** Takes the launch screen away once the app is ready, and it has had its moment. */
export function useLaunchScreen(ready: boolean) {
  useEffect(() => {
    const wait = splashDelay({
      now: performance.now(),
      shownAt: shownAt(),
      ready,
      reduced: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    });
    if (wait === null) return;
    const timer = setTimeout(hideSplash, wait);
    return () => clearTimeout(timer);
  }, [ready]);
}
