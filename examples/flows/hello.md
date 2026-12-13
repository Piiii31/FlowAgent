---
flowagent: 1
name: Hello ideas
description: Brainstorms three ideas about a topic, then picks the best one.
inputs:
  topic: { type: text, label: "Topic", required: true }
budget_usd: 0.30
---
# Hello ideas

Two small Haiku steps: the first proposes three ideas, the second picks the best.

Without FlowAgent, you can paste this into Claude Code: "Give three project
ideas about my topic, then pick the best one and say why."

```flow
nodes:
  - id: ideas
    type: agent
    model: haiku
    prompt: "Give three short, concrete project ideas about: {{inputs.topic}}"
  - id: pick
    type: agent
    model: haiku
    prompt: |
      Pick the best of these ideas and say why in two sentences.

      {{ideas.output}}
edges:
  - ideas -> pick
```
