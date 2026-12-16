import { describe, expect, it } from "vitest";
import { isRemovedApp } from "./removedApp";

describe("isRemovedApp", () => {
  it("knows the settings an app used to have", () => {
    expect(isRemovedApp({ app: "crm" })).toBe(true);
  });

  it("leaves every other connector alone", () => {
    for (const config of [
      { app: "crm", command: "node" },
      { app: 3 },
      { url: "https://example.com" },
      { command: "npx", args: ["x"] },
      "crm",
      null,
      undefined,
      [],
    ])
      expect(isRemovedApp(config), JSON.stringify(config)).toBe(false);
  });
});
