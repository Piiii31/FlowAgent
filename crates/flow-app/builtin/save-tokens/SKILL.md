---
name: save-tokens
description: Which model and effort each step of a flow needs, and other ways to make a flow cost less. Load it before you choose them, or when the person wants a flow to be cheaper.
---
Every step is a separate Claude run and pays for what it reads and what it writes.

Choose the model by what the step has to do.
- haiku: sorting, tagging, short writing, checking against a clear rule.
- sonnet: most work, such as research, writing and code.
- opus: hard reasoning, weighing evidence, judging between answers.
- fable: only the hardest problems.

Effort is how much the model thinks. Low suits simple steps and medium most; go higher only when getting it wrong is costly.

Elsewhere
- A prompt should name only the earlier results it uses, as {{step.output}}.
- Ask for a short answer where one will do, since later steps pay to read it.
- A debate runs every participant once a round, so keep both numbers small.
- A loop needs a clear `until` and a small max_iterations.
- Give a step only the skills and permissions it uses.
- Use split only when the parts can be done apart.

When the person asks for cheaper, say which steps you would change and what might get worse.
