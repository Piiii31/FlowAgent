---
flowagent: 1
name: Weekly update
description: Turns rough notes into a team update, using one of Anthropic's own skills, and lets you approve it first.
inputs:
  notes: { type: text, label: "What happened this week, in rough notes", required: true }
requires:
  skills:
    - { repo: anthropics/skills, path: skills/internal-comms, ref: c82f95bc9d46711013adb11f692bcd915f559ce0 }
permissions: [Read]
budget_usd: 0.75
---
# Weekly update

A writer with the `internal-comms` skill drafts the update. You read it and change
what you like. A second, cheaper step then makes it shorter.

The skill is pinned to one commit, so you get the version this flow was written
with. FlowAgent shows what is in it before installing:

```
flowagent skills install --flow weekly-update.md
```

Without FlowAgent, you can paste this into Claude Code with the `internal-comms`
skill installed: "Write my team's weekly update from these notes, then cut it to
the points a busy reader needs."

```flow
nodes:
  - id: draft
    type: agent
    model: sonnet
    skills: [internal-comms]
    prompt: |
      Write a weekly team update from these notes. Do not invent anything the notes do not say.

      {{inputs.notes}}
  - { id: approve, type: checkpoint, message: "Is this what you want to send?" }
  - id: tighten
    type: agent
    model: haiku
    prompt: |
      Cut this update to what a busy reader needs, keeping every fact and the same headings:

      {{approve.output}}
edges:
  - draft -> approve
  - approve -> tighten
```
