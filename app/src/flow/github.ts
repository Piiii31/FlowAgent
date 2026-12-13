// What the app says about the GitHub connection. The token itself never comes here.

import type { GithubAccount, TokenState } from "../api";

export interface GithubStatus {
  kind: "none" | "checking" | "ok" | "limited" | "refused";
  text: string;
}

export function githubStatus(
  token: TokenState | null,
  account: GithubAccount | null,
  error: string | null,
): GithubStatus {
  if (!token) return { kind: "checking", text: "Checking…" };
  if (!token.stored && !token.environment) return { kind: "none", text: "Not connected." };
  if (error) return { kind: "refused", text: error };
  if (!account) return { kind: "checking", text: "Checking the token with GitHub…" };
  const who = `Connected as ${account.login}.`;
  if (account.can_publish === false) {
    return {
      kind: "limited",
      text: `${who} This token cannot publish. Make a new one with the “gist” permission.`,
    };
  }
  return {
    kind: "ok",
    text: token.environment && !token.stored ? `${who} The token comes from GITHUB_TOKEN on this computer.` : who,
  };
}
