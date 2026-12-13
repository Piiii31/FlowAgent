/** A short message about something that just happened. */
export interface Toast {
  kind: "done" | "error" | "info";
  text: string;
  action?: { label: string; run: () => void };
}

/** Milliseconds before it goes by itself. An error stays until it is closed. */
export function toastTimeout(toast: Toast): number | null {
  if (toast.kind === "error") return null;
  return toast.action ? 8000 : 5000;
}
