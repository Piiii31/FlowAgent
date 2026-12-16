// Flows made before 0.2 may still name one of the apps FlowAgent used to have.
// Apps are gone, so such a connector only says so.

/** Whether a connector's settings are what an app looked like: nothing but `{"app": "<id>"}`. */
export function isRemovedApp(config: unknown): boolean {
  if (typeof config !== "object" || config === null || Array.isArray(config)) return false;
  const entries = Object.entries(config);
  return entries.length === 1 && entries[0][0] === "app" && typeof entries[0][1] === "string";
}
