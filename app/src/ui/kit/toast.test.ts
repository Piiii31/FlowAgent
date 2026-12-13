import { describe, expect, it } from "vitest";
import { toastTimeout } from "./toast";

const action = { label: "Undo", run: () => {} };

describe("how long a message stays", () => {
  it("keeps an error until it is closed", () => {
    expect(toastTimeout({ kind: "error", text: "No." })).toBeNull();
    expect(toastTimeout({ kind: "error", text: "No.", action })).toBeNull();
  });
  it("leaves more time when there is something to press", () => {
    expect(toastTimeout({ kind: "info", text: "Step deleted", action })).toBe(8000);
  });
  it("otherwise goes after five seconds", () => {
    expect(toastTimeout({ kind: "done", text: "Saved." })).toBe(5000);
    expect(toastTimeout({ kind: "info", text: "Stop the run first." })).toBe(5000);
  });
});
