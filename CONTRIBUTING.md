# Contributing

The easiest way to help is to share a flow. The next is to fix something.

## Share a flow

A good example flow in `examples/flows`:

- does one useful thing, and says what in its `description`;
- sets `budget_usd`;
- asks for as few permissions as it can, and no MCP server unless it is the point;
- pins every skill to a full commit;
- explains in its notes what you could paste into plain Claude Code instead.

`cargo test` checks every example.

## Change the code

| Folder | What is in it |
|---|---|
| `crates/flow-core` | The `.md` format, and what makes a flow valid |
| `crates/flow-runner` | Runs a flow on Claude Code, with the limits each step gets |
| `crates/skill-hub` | Finds, reads and installs skills from GitHub |
| `crates/flow-app` | History, schedules, drafting, skill search and the token saver, with no window |
| `crates/flowagent-cli` | The `flowagent` command |
| `app` | The desktop app: `app/src` is the UI, `app/src-tauri` a thin shell over `flow-app` |

Write the test first. Logic belongs where a plain test can reach it: in a crate,
or in `app/src/flow` for the UI.

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test

cd app
npm test
npm run build
```

Tests never call the real Claude. The few that do are ignored by default; run
them with `cargo test -- --ignored`. They cost a few cents. That also runs one
test that writes to your system keychain and removes what it wrote, and the
token saver's, which downloads its pinned version from GitHub and needs Python.

## Things we will not do

- Skip Claude Code's permission checks.
- Run anything from a flow before the person has seen what it uses.
- Ask for an API key.

If you find a way around one of these, please do not open a public issue. Use
"Report a vulnerability" under the repository's Security tab.
