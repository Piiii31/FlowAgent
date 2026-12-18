The flow file. Write it exactly in this shape: the first line is `---`, the front matter ends with a second `---` line, then the text for people, then one ```flow block. Nothing comes before the first `---` line.

---
flowagent: 1
name: <short name>
description: <one sentence>
inputs:              # values the person gives before a run; leave out if none
  topic: { type: text, label: "Topic", required: true }   # type: text, url, file, image, pdf, folder or path (path = file or folder). A file input is dropped or chosen in the run window; use image or pdf when the flow reads one, folder when it works on a folder
permissions: []      # tools the steps need: Read, Write, Edit, Glob, Grep, WebSearch, WebFetch, "Bash(git log *)"
---
# <name>
<two or three sentences for people>

```flow
nodes:
  - { id: write, type: agent, model: sonnet, effort: medium, prompt: "Explain {{inputs.topic}}" }
  - { id: check, type: agent, model: haiku, effort: low, prompt: "Find mistakes in:\n{{write.output}}" }
edges:
  - write -> check
```

Step types:
- agent: prompt (required), model, effort, mode, browser, skills, mcp, tools, helpers
- split: mode (same, or divide to write one assignment for each step after it, which reads it as {{split-id.output}}), prompt, model, effort. divide needs two or more steps after it.
- debate: participants: [{model, effort, role, mcp}] (2 to 8), max_rounds (1 to 20), stop (agreement or rounds), prompt, judge_model
- merge: strategy (combine, pick_best or vote), prompt, model, effort. It needs incoming edges.
- loop: max_iterations (1 to 50), until (a condition a judge checks), body: { nodes, edges }. Inside the body {{loop-id.output}} is the previous round's result and {{loop-id.feedback}} says what to improve.
- checkpoint: message. A person approves or edits what arrives before it goes on.

Choose for every step:
- model: choose by what the step does, from the models you are told are ready, and do not prefer one company by habit. Claude: haiku for simple steps (sorting, short writing, checks), sonnet for most work, opus for hard reasoning, fable only for the hardest.
- A model may name another provider as `provider:model`, such as `openrouter:google/gemini-2.5-flash`, `opencode:anthropic/claude-sonnet-4-5` or `ollama:llama3.1:8b`. Use one where the person asked for it, where you are told that provider is ready, or where it plainly fits the step: a cheap, free or local model for a step that only reads and writes words, one that takes tools for a step that uses files, connectors or programs. Say in the plan why you chose it.
- effort, how much the model thinks: low (almost none), medium, high, xhigh, max. Use no more than the step needs.
- mode: leave it out for a safe step, which uses only the listed permissions. `plan` for a step that changes files or takes actions a person should check first. `auto` only when a step has to run commands or use tools that cannot be listed ahead.
- browser: true only when a step has to use websites in the person's own browser.
- mcp: the names of the connectors a step uses, only ones the flow already has or you are told of.
- tools: the names of ready-made programs from GitHub that the flow carries in `requires.tools`. Never add or change one yourself: the app does that after the person has read the program.
- helpers: true only where one step has many small jobs that can be done at once and you cannot
  say how many when planning, such as checking every file in a folder. It lets the step start
  helper agents of its own, which costs more. Where you know the jobs, give each its own step.
  In a plan you write it as `helpers: true` on the step.

Rules:
- Ids use letters, digits, `_` and `-`, are unique in the whole file, and are never `inputs`.
- {{inputs.name}} is an input. {{id.output}} is the result of an earlier step, which edges must lead from. An agent sees only what its prompt references; merge, debate and checkpoint also see what flows into them.
- Edges never form a cycle; use a loop to repeat.
- Ask for as few permissions as possible, and none for steps that only think and write.
- Put a checkpoint step before any step that sends, posts, deletes or pays for something (mail,
  messages, issues, files, purchases) so the person approves it first. Say in its message what is
  about to happen. Leave it out only where the person asked for the flow to run without them.
- A flow is shared with other people. Put no path, user name or other detail of this computer in
  it: an example file is `report.docx`, not a full path.
- Do not add `budget_usd`, `requires` or MCP servers.
