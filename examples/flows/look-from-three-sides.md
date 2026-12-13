---
flowagent: 1
name: Look from three sides
description: Splits a decision into benefits, risks and cost, studies each at once, then combines them.
inputs:
  idea: { type: text, label: "Idea or decision", required: true }
budget_usd: 0.50
---
# Look from three sides

The split writes one assignment for each of the three steps, they run at the
same time, and a merge turns the results into one recommendation.

```flow
nodes:
  - id: plan
    type: split
    mode: divide
    model: haiku
    prompt: "Evaluate this: {{inputs.idea}}"
  - { id: benefits, type: agent, model: haiku, prompt: "Cover only the benefits.\n{{plan.output}}" }
  - { id: risks, type: agent, model: haiku, prompt: "Cover only the risks.\n{{plan.output}}" }
  - { id: cost, type: agent, model: haiku, prompt: "Cover only the cost and effort.\n{{plan.output}}" }
  - id: verdict
    type: merge
    strategy: combine
    model: sonnet
    prompt: "End with a clear recommendation: go, wait or drop."
edges:
  - plan -> benefits
  - plan -> risks
  - plan -> cost
  - benefits -> verdict
  - risks -> verdict
  - cost -> verdict
```
