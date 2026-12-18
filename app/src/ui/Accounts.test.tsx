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

  test("lets another be added by name, and signed in to in the same press", () => {
    const html = shown(rows);
    expect(html).toContain("Add and sign in");
    expect(html).not.toContain("Add account");
  });

  test("says what to do next for an account that is not signed in", () => {
    expect(shown(rows)).toContain("Not signed in yet");
  });

  test("says it is waiting while the person signs in in the browser, and offers to check at once", () => {
    const html = shown([{ id: "work", name: "Work", own: false, state: "waiting" }]);
    expect(html).toContain("Waiting for you to finish in your browser");
    expect(html).toContain("I have finished signing in to Work");
    // It is not asked to sign in a second time while it waits.
    expect(html).not.toContain("Sign in to Work");
  });

  test("offers names to add in one press, except the ones already used", () => {
    const html = shown([{ id: "own", name: "Your Claude Code", own: true, state: "ready" }]);
    for (const name of ["Work", "Personal", "Team"]) expect(html).toContain(`Add ${name}`);
    const used = shown([
      { id: "own", name: "Your Claude Code", own: true, state: "ready" },
      { id: "w", name: "work", own: false, state: "ready" },
    ]);
    expect(used).not.toContain("Add Work");
    expect(used).toContain("Add Personal");
  });

  test("explains why another account is worth having, in a line", () => {
    expect(shown(rows)).toMatch(/limit/i);
  });

  test("reminds that each account is bound by its provider's own terms", () => {
    expect(shown(rows)).toMatch(/terms/i);
  });
});
