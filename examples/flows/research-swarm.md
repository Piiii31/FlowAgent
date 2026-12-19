---
flowagent: 1
name: Research swarm
description: Three small research flows work on one topic at the same time, each from its own side and on its own model, and a last step combines what they found.
inputs:
  topic: { type: text, label: "Topic to research", required: true }
budget_usd: 1.00
---
# Research swarm

Each lane below is a flow of its own with its own inputs, set apart from the rest: it sees only
what it is given. The lanes run at the same time. Change a lane's model to try another, or
replace a lane with a flow you saved (use the "Call a flow" card).

```flow
nodes:
  - id: facts
    type: flow
    description: What is known, with sources
    with:
      topic: "{{inputs.topic}}"
    body:
      nodes:
        - { id: facts_find, type: agent, model: haiku, prompt: "List the most important facts about: {{inputs.topic}}. Keep each to one line." }
        - { id: facts_check, type: agent, model: haiku, prompt: "Remove anything in this list that is a guess or may be wrong, and say how sure you are of the rest.\n{{facts_find.output}}" }
      edges:
        - facts_find -> facts_check
  - id: doubts
    type: flow
    description: What could be wrong or missing
    with:
      topic: "{{inputs.topic}}"
    body:
      nodes:
        - { id: doubts_find, type: agent, model: sonnet, prompt: "What do people often get wrong, or leave out, about: {{inputs.topic}}? Name the three biggest mistakes." }
  - id: next
    type: flow
    description: What to read or try next
    with:
      topic: "{{inputs.topic}}"
    body:
      nodes:
        - { id: next_find, type: agent, model: haiku, prompt: "Suggest the best three things to read, watch or try to learn about: {{inputs.topic}}, and why each." }
  - id: report
    type: merge
    strategy: combine
    model: sonnet
    prompt: "Write one short briefing on {{inputs.topic}}: what is known, what to doubt, and what to do next."
  - { id: shown, type: output, name: briefing.md }
edges:
  - facts -> report
  - doubts -> report
  - next -> report
  - report -> shown
```
