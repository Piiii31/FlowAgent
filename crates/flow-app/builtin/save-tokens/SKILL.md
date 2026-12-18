---
name: save-tokens
description: Which model and effort each step of a flow needs, and other ways to make a flow cost less. Load it before you choose them, or when the person wants a flow to be cheaper.
---
Every step is a separate AI run, by Claude or by another model the person has connected, and pays for what it reads and what it writes.

Choose the model by what the step has to do.
- haiku: sorting, tagging, short writing, checking against a clear rule.
- sonnet: most work, such as research, writing and code.
- opus: hard reasoning, weighing evidence, judging between answers.
- fable: only the hardest problems.

The same rule holds for the other models the person has connected, written as provider:model. A free or local model suits sorting, tagging and short writing. Give a step that needs tools, a very long input or hard reasoning a stronger model, from any provider. Models of OpenRouter that end in :free often cannot use tools.

Effort is how much the model thinks. Low suits simple steps and medium most; go higher only when getting it wrong is costly.

Elsewhere
- A prompt should name only the earlier results it uses, as {{step.output}}.
- Ask for a short answer where one will do, since later steps pay to read it.
- A debate runs every participant once a round, so keep both numbers small.
- A loop needs a clear `until` and a small max_iterations.
- Give a step only the skills and permissions it uses.
- Use split only when the parts can be done apart.

When the person asks for cheaper, say which steps you would change and what might get worse.
