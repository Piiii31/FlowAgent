---
flowagent: 1
name: Improve until good
description: Writes a post, then rewrites it until a judge is satisfied.
inputs:
  topic: { type: text, label: "Topic", required: true }
  goal: { type: text, label: "What good looks like", default: "it is under 80 words, has a concrete example and no buzzwords" }
budget_usd: 0.50
---
# Improve until good

Each round sees the previous draft and the judge's notes. It stops when the goal
is met, or after four rounds.

```flow
nodes:
  - id: polish
    type: loop
    max_iterations: 4
    until: "{{inputs.goal}}"
    body:
      nodes:
        - id: draft
          type: agent
          model: haiku
          prompt: |
            Write a short post about: {{inputs.topic}}
            It must meet this goal: {{inputs.goal}}

            Previous draft (empty on the first try):
            {{polish.output}}

            What to improve:
            {{polish.feedback}}
```
