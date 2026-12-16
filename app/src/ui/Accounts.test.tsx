import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { AccountList, type AccountRow } from "./Accounts";

const rows: AccountRow[] = [
  { id: "own", name: "Your Claude Code", own: true, state: "ready" },
  { id: "work", name: "Work Pro", own: false, state: "signedOut" },
  { id: "home", name: "Home", own: false, state: "checking" },
];
const noop = () => {};
const shown = (list: AccountRow[]) =>
  renderToStaticMarkup(
    <AccountList accounts={list} onAdd={noop} onSignIn={noop} onRemove={noop} onRefresh={noop} />,
  );

describe("the list of accounts", () => {
  test("names each account and says whether it is signed in", () => {
    const html = shown(rows);
    expect(html).toContain("Your Claude Code");
    expect(html).toContain("Work Pro");
    expect(html).toContain("Signed in");
    expect(html).toContain("Not signed in");
    expect(html).toContain("Checking");
  });

  test("offers to sign in only where nobody is, and to remove only what was added", () => {
    const html = shown(rows);
    expect(html).toContain("Sign in to Work Pro");
    expect(html).not.toContain("Sign in to Your Claude Code");
    expect(html).toContain("Remove Work Pro");
    expect(html).not.toContain("Remove Your Claude Code");
  });

  test("lets another be added by name", () => {
    expect(shown(rows)).toContain("Add account");
  });

  test("reminds that each account is bound by its provider's own terms", () => {
    expect(shown(rows)).toMatch(/terms/i);
  });
});
