# Claude Code CLI spikes

Checked against Claude Code 2.1.300 on Windows, model `haiku`, 2026-12-10.

## Token cost of a node (prompt: "Reply with exactly: OK")

| Flags | Tools | Skills | MCP servers | Input tokens (cache write + read) |
|---|---|---|---|---|
| none (a heavily customised machine) | 389 | 1127 | 15 | ~74,000 |
| `--setting-sources "" --strict-mcp-config` | 26 | 17 (built-in) | 0 | ~22,300 |
| the above + `--tools Read` | 1 | 17 | 0 | ~5,800 |
| the above + `--tools "" --disable-slash-commands` | 0 | 0 | 0 | ~4,700 |
| the above + `--system-prompt`, git status and memory off | 0 | 0 | 0 | ~650 to 800 |

**Decision:** every node runs isolated, with FlowAgent's own short system prompt. Logging in with a Claude subscription still works with these flags. `--bare` is not usable because it skips that login.

## Verified behaviour

- Prompt can be sent on stdin. This avoids Windows command-line length and quoting limits.
- `--output-format stream-json` needs `--verbose`.
- Event types seen: `system/init`, `system/permission_denied`, `system/thinking_tokens`, `assistant`, `user`, `rate_limit_event`, `stream_event` (with `--include-partial-messages`), `result`.
- `result` fields: `subtype`, `is_error`, `result`, `structured_output`, `total_cost_usd`, `usage`, `session_id`, `permission_denials[].tool_name`.
- `--plugin-dir` with `.claude-plugin/plugin.json` + `skills/<name>/SKILL.md` works. The skill is called `<plugin>:<name>` and needs the `Skill` tool.
- A skill whose folder name differs from the `name` in its SKILL.md still loads and is used.
- `--json-schema` puts the object in `result.structured_output`.
- `--session-id <uuid>` then `--resume <uuid>` keeps context in print mode (not with `--no-session-persistence`).
- Going over `--max-budget-usd`: exit code 1, `subtype: "error_max_budget_usd"`, no `result` field. The cap can be overshot slightly.
- With `--permission-mode dontAsk`, a blocked tool is listed in `permission_denials`, but the run still ends as `success`. The runner must report this itself.
- On `--resume`, `total_cost_usd` is the running total of the whole session, while `usage` is this call only. `--max-budget-usd` applies to this call only.
- `--json-schema` works with `--tools ""` and `dontAsk`, and together with `--resume`.
- `--mcp-config` with `--strict-mcp-config` connects. `--tools ""` does not remove MCP tools, and in `dontAsk` each must be allowed as `mcp__server` or `mcp__server__tool`.
- `--mcp-config` expands `${NAME}` from the environment in arguments and `env` values.
- Skills still load when the system prompt is replaced.

## Holes that isolation flags do not close

Each was reproduced, and each now has a test.

| Hole | Effect | Fix |
|---|---|---|
| `@path` in a prompt | Attaches any file on disk, even with `--tools ""` or `Read` denied | env `CLAUDE_CODE_DISABLE_ATTACHMENTS=1` |
| Prompt starting with `/` | Run as a command, never reaches the model | Text is put in front of it |
| `hooks` in SKILL.md | Runs commands with no permissions | `--settings` `disableAllHooks`, and the field is removed |
| `allowed-tools` in SKILL.md | Widens `Bash(git *)` to any command | The field is removed from the copy |
| `!\`command\`` in SKILL.md | Runs on load when Bash is allowed | `--settings` `disableSkillShellExecution` |

## What every call was told about the user

Isolation flags do not stop this. A node was asked to repeat what it had been given:

| Detail | Fix |
|---|---|
| Git branch, last commit and file names around the working folder | env `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1` |
| Claude's private memory notes for that folder | env `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1` |
| The account's email address | **No switch exists** (only `--bare` drops it, with the login). The system prompt says never to repeat or send it |
| Working folder path, operating system, date | Not removed |

The email rule is an instruction to the model, not a block.

The working folder's own `.claude` skills, commands and hooks and its `CLAUDE.md`
are not loaded. A prompt starting with `!` does not run anything.

After upgrading Claude Code, run `cargo test -- --ignored`.

## Open items (later milestones)

- Whether a node needs the project's `CLAUDE.md` (`--setting-sources project`).

## Plan 2 (2026-12-11, Claude Code 2.1.300, about $0.03)

- **MCP tools need an allow rule.** With `--permission-mode dontAsk` and only `--mcp-config`, the server connects but every call is denied. `--allowedTools mcp__<server>` allows all of that server's tools.
- **Startup report.** The `system/init` event lists `mcp_servers` with `connected` or `failed`. It comes before any model call, so a made-up model id gives a free check.
- **Chrome.** `claude -p --chrome` connects `claude-in-chrome` (22 tools), also with `--setting-sources ""` and `--strict-mcp-config`.
- **Plan mode headless.** `ExitPlanMode` is not available. Claude writes a plan file under `~/.claude/plans/` when it has `Write`, and gives the plan in its final text. Resuming the session with another permission mode and tool list carries the plan out.
- **Auto mode headless.** Works with Haiku 5.5; commands run without allow rules.
- **Structured output and resume.** `--json-schema` works with `--session-id`, then `--resume`; the second answer builds on the first.
- **Older models and thinking.** `--model claude-opus-4-6` is accepted. `MAX_THINKING_TOKENS=0` is accepted on `claude-haiku-4-5`.

## 2026-12-11: asking the person during a run (for the Workspace chat)

Claude Code 2.1.300, Haiku, empty scratch folders. Under one cent.

`claude -p --input-format stream-json --output-format stream-json --permission-prompt-tool stdio`
with the user message as one JSON line on stdin:

- Before a tool that needs permission, stdout gets
  `{"type":"control_request","request_id":…,"request":{"subtype":"can_use_tool","tool_name":…,"input":{…},"tool_use_id":…}}`.
- The answer goes to stdin:
  `{"type":"control_response","response":{"subtype":"success","request_id":…,"response":{"behavior":"allow","updatedInput":{…}}}}`
  or `{"behavior":"deny","message":…}`. The run goes on either way.
- `--permission-mode default`: Write and a shell command both asked.
- `--permission-mode acceptEdits`: a file inside the folder was written without
  asking; one in the parent folder asked.
- `--permission-mode plan`: `ExitPlanMode` asked, with the whole plan in `input.plan`.
- On Windows the shell tool was `PowerShell`, not `Bash`.
- stdin is closed after the `result` line, and the process exits.

In `default` mode, read-only commands (`Get-ChildItem`, `Get-Content a.txt`) ran without a `control_request`, and `New-Item` asked. Reading outside the working folder asked, both with `Read` and with `Get-Content ..\file`. So the screen says "reads this folder on its own, asks before it changes anything or looks outside", not "asks before it runs anything".

## 2026-12-13: helper agents in a step

Claude Code 2.1.300, Haiku, empty scratch folders, the same arguments a step gets.
Under one cent.

- `--tools "Read,Agent"` lists the tool as `Task` in the start report; calls name it `Agent`.
- A helper gets only the step's tools. Asked to write a file in a step without
  Write, it had no tool that could, and no file appeared.
- Claude Code gives a helper the account's email address, and the built-in
  kinds (`general-purpose`, `web-fetch` and others) know none of the step's rules
  and can start helpers of their own.
- `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS=1` plus `--agents '{"helper": …}'`
  leaves that one kind. With `"disallowedTools": ["Agent","Task"]` it cannot
  start helpers. Asking for `general-purpose` then fails: "Agent type not found".
- With `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`, two calls in one message ran
  side by side and both finished before the step went on.

The lines on stdout, all with the call's `tool_use_id`:

- `{"type":"system","subtype":"task_started","task_type":"local_agent","description":…,"prompt":…}`
- `{"type":"system","subtype":"task_progress","description":"Reading notes.txt",…}`
- `{"type":"system","subtype":"task_notification","status":"completed","summary":…}`
- A `user` line with the tool result, whose `tool_use_result` has `agentId`,
  `status` and the whole answer in `content`.
- Lines from inside a helper carry `parent_tool_use_id`. Its words never come
  as `stream_event` text.
