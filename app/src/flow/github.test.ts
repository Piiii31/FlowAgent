import { describe, expect, it } from "vitest";
import { githubStatus } from "./github";

const stored = { stored: true, environment: false };
const none = { stored: false, environment: false };

describe("what the GitHub connection says", () => {
  it("says so when there is no token", () => {
    expect(githubStatus(none, null, null)).toEqual({ kind: "none", text: "Not connected." });
  });

  it("waits while it is not known yet", () => {
    expect(githubStatus(null, null, null).kind).toBe("checking");
    expect(githubStatus(stored, null, null)).toEqual({
      kind: "checking",
      text: "Checking the token with GitHub…",
    });
  });

  it("names the account when all is well", () => {
    expect(githubStatus(stored, { login: "octo", can_publish: true }, null)).toEqual({
      kind: "ok",
      text: "Connected as octo.",
    });
    // A fine-grained token does not say, so it is not held against it.
    expect(githubStatus(stored, { login: "octo", can_publish: null }, null).kind).toBe("ok");
  });

  it("says where a token from the environment comes from", () => {
    expect(
      githubStatus({ stored: false, environment: true }, { login: "octo", can_publish: true }, null).text,
    ).toBe("Connected as octo. The token comes from GITHUB_TOKEN on this computer.");
  });

  it("says when the token cannot publish, and what to do", () => {
    const said = githubStatus(stored, { login: "octo", can_publish: false }, null);
    expect(said.kind).toBe("limited");
    expect(said.text).toContain("octo");
    expect(said.text).toContain("“gist”");
  });

  it("passes on what GitHub refused", () => {
    expect(githubStatus(stored, null, "GitHub did not accept the token.")).toEqual({
      kind: "refused",
      text: "GitHub did not accept the token.",
    });
  });

  it("an error with no token saved is just not connected", () => {
    expect(githubStatus(none, null, "x").kind).toBe("none");
  });
});
