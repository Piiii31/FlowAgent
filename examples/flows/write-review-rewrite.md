---
flowagent: 1
name: Write, review, rewrite
description: One small flow drafts, a second flow on another model reviews the draft, and a third rewrites it using the review. Each flow is given what the one before made.
inputs:
  brief: { type: text, label: "What should it say?", required: true }
budget_usd: 0.75
---
# Write, review, rewrite

A flow can be given what another flow made. Here the draft goes to the reviewer, and the
draft and the review go to the rewriter. Each is a flow of its own, so you can swap it for one you
saved, or run it on a different model.

```flow
nodes:
  - id: draft
    type: flow
    description: Writes a first version
    with:
      brief: "{{inputs.brief}}"
    body:
      nodes:
        - { id: draft_write, type: agent, model: haiku, prompt: "Write a first version of this, in plain words:\n{{inputs.brief}}" }
  - id: review
    type: flow
    description: Reads it as a hard editor would
    with:
      text: "{{draft.output}}"
    body:
      nodes:
        - { id: review_read, type: agent, model: sonnet, prompt: "You are a strict editor. List what is unclear, wrong or missing in this text, most important first:\n{{inputs.text}}" }
  - id: rewrite
    type: flow
    description: Writes the final version
    with:
      text: "{{draft.output}}"
      notes: "{{review.output}}"
    body:
      nodes:
        - { id: rewrite_write, type: agent, model: sonnet, prompt: "Rewrite this text so that every point in the notes is dealt with. Keep it short.\n\nText:\n{{inputs.text}}\n\nNotes:\n{{inputs.notes}}" }
  - { id: shown, type: output }
edges:
  - draft -> review
  - draft -> rewrite
  - review -> rewrite
  - rewrite -> shown
```
