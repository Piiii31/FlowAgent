// The one notice that slides in from the top of the window. A newer one replaces it.

export interface NoticeCard {
  kind: "done" | "failed" | "info";
  title: string;
  text: string;
  action?: { label: string; run: () => void };
}

export interface Notice extends NoticeCard {
  id: number;
}

let current: Notice | null = null;
let last = 0;
const listeners = new Set<() => void>();
const emit = () => listeners.forEach((listener) => listener());

export const currentNotice = () => current;

export function subscribeNotice(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** Shows the notice, in place of any that is there. Returns its number. */
export function showNotice(card: NoticeCard): number {
  current = { ...card, id: ++last };
  emit();
  return current.id;
}

/** Closes that notice, unless a newer one has taken its place. */
export function hideNotice(id: number) {
  if (current?.id !== id) return;
  current = null;
  emit();
}

/** How long it stays, in milliseconds: longer when something went wrong. */
export const noticeLife = (kind: NoticeCard["kind"]) => (kind === "failed" ? 12_000 : 7_000);
