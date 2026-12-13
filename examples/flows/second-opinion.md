---
flowagent: 1
name: Second opinion
description: Two models answer a question, discuss it, and report what they agree on.
inputs:
  question: { type: text, label: "Question", required: true }
budget_usd: 1.00
---
# Second opinion

One model proposes, another challenges, and a cheap judge stops the talk as soon
as they agree.

Without FlowAgent, you can paste this into Claude Code: "Answer my question,
then argue against your own answer, then give your final view."

```flow
nodes:
  - id: talk
    type: debate
    prompt: "{{inputs.question}}"
    max_rounds: 3
    participants:
      - { model: sonnet, role: Proposer }
      - { model: haiku, role: Critic }
  - id: answer
    type: agent
    model: haiku
    prompt: |
      Write this conclusion as a short, direct answer to the question.

      Question: {{inputs.question}}

      Conclusion: {{talk.output}}
edges:
  - talk -> answer
```
