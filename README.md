<p align="center">
  <img src="docs/images/banner.svg" alt="FlowAgent. Build. Automate. Flow." width="100%">
</p>

<p align="center">
  <a href="#the-idea">The idea</a> ·
  <a href="#core-features">Features</a> ·
  <a href="#what-you-can-use-it-for">Uses</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#where-it-is-going">Roadmap</a> ·
  <a href="#contributing">Contribute</a>
</p>

<h3 align="center">Say what you want. See it as a flow. Run it on any AI. Share it as one file.</h3>

FlowAgent turns a job you would hand to an AI into a **flow**: a few steps you
can see, change, run again and send to anyone. A flow is one plain `.md` file. It
runs on Claude Code, Gemini, Codex or a model on your own computer, and it stops
spending when you say.

![A flow open in FlowAgent: ready-made steps on the left, the flow from Start to Notify in the middle with a suggested skill on one step, and Claude on the right proposing a change to the flow](docs/images/app.png)

**Status: beta (v0.2).** [Download it from Releases](https://github.com/Piiii31/FlowAgent/releases),
or build it yourself (see [Quick start](#quick-start)). Tried on Windows only.
Claude steps use your Claude Code login and need no key. Other models are
optional: see [Other models](#other-models).

## The idea

A chat with an AI is gone when you close it. You cannot see what it did, repeat
it tomorrow, or give it to a colleague.

A **flow** is the job written down: first this, then that, each step with its own
model, tools and limits. You see all of it before anything runs. You can change
one step and run it again. When an account runs out of room, the run waits and
carries on where it stopped. And because the whole flow is one file, sharing it
is sending a message.

> **Chats are for asking. Flows are for doing the same work again, and trusting it.**

What that gives you:

- **You see it.** Every step, what it may use and what it can cost, before it runs.
- **It keeps its place.** A limit pauses a run; it does not start it over.
- **It is yours.** One file, any model, your own computer. FlowAgent has no
  server and no account. Your keys stay in your system's password store.

## Core features

| | Feature | What it does for you |
|---|---|---|
| 🧩 | **Visual flows** | Join steps on a canvas, or say what you want and let Claude plan them |
| 📄 | **One file per flow** | A flow is plain markdown: readable, easy to share and to review |
| 🤖 | **Your Claude Code** | Each step has its own model, skills, connectors and permissions |
| 🌐 | **Any model** | A step can run on Gemini CLI, Codex CLI, a local model (Ollama, LM Studio) or an API key (OpenAI, Anthropic, OpenRouter, DeepSeek, Groq, Mistral). See [Other models](#other-models) |
| 🔌 | **Connectors** | Add MCP servers such as GitHub or Linear to a step. Each shows as a card under its step |
| 📦 | **Programs from GitHub** | A flow can name a public program for a job, such as finding leads. You see it and its setup first, and nothing is downloaded until you say |
| 🧠 | **Skills** | Search GitHub, read every file, then install |
| ⏸️ | **Limits that do not lose work** | When an account runs out, the run waits, and carries on where it stopped, as the same or another account |
| 💸 | **Spending limits** | A run warns you near your limit, then pauses and asks: allow more, use a cheaper model, or stop. Limits for a day and a month too |
| 🚧 | **Step guards** | In developer mode a step can have a most of turns, minutes and tool calls, and one stuck repeating itself is stopped |
| ⏰ | **Schedules** | Run a flow every day, week or few hours |
| 🧾 | **Run history** | Every answer and its cost, kept on your computer |
| 🛡️ | **Safety first** | You see what a flow would use before anything runs |
| 🧭 | **Easy to start** | Type what you want in one box on Home, press **Check my setup**, and **Try it small first** before a full run |

## What you can use it for

- **Everyday writing:** turn rough notes into a weekly update, or draft follow-ups.
- **Code work:** have one step write code and another review it.
- **Research:** split a question into parts, search each, then combine the answers.
- **Better decisions:** let two models debate and report where they agree.
- **Routine jobs:** schedule a flow that runs on its own each morning.
- **Team sharing:** send a flow as one file; the other person can change it to
  fit their work.

## How it works

```mermaid
flowchart LR
    A([Say what you want]) --> B[Check the steps]
    B --> C{Run}
    C --> D[The model you chose does each step]
    D --> E([Read and keep the answers])
```

1. **Make a flow.** Start from a template, draw it, or describe it in one
   sentence.
2. **Check it.** Each card is one job. Set its model, skills and what it may do.
3. **Run it.** Each step is a separate run on the model you chose, and its
   answer feeds the next one.
4. **Keep or share it.** Save the file, publish it to a Gist, or schedule it.

![Home, with ways to start, favorite flows, recent runs and templates](docs/images/home.png)

![The Help page, with a picture of a flow and three steps to start](docs/images/help.png)

## Quick start

You need:

- [Claude Code](https://claude.com/claude-code), installed and logged in
- [Rust](https://rustup.rs)
- [Node.js](https://nodejs.org) 22 or newer

```sh
git clone https://github.com/Piiii31/FlowAgent.git
cd FlowAgent/app
npm install
npm run tauri dev       # run the desktop app
npm run tauri build     # or make installers, in target/release/bundle
```

On Linux, Tauri also needs `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`,
`librsvg2-dev` and `patchelf`.

In the app, choose **Try an example** and press **Run flow**. Press F1 for help.

## The desktop app in detail

It opens on **Home**: a box where you type what the flow should do, a short setup
list (a model that works, a working folder, your first run, and GitHub if you
want it), four ways to start, your favorite flows, recent runs and templates.
In the app you can:

- press **Check my setup** on Home to see what works and what needs you: Claude
  Code, your folder, other models, GitHub, and the connectors and programs of the
  open flow. Each line that needs you has a button that goes to the fix. It only
  looks, so it costs nothing;
- tick **Try it small first** in the box that opens when you press Run. It runs a
  copy of the flow on the cheapest Claude model, with loops and debates cut short
  and a stop at $0.25. The flow itself is not changed;
- press **Run every morning** under Results after a run that worked, to open the
  schedule form;

- open a flow someone sent you: choose the file, drop it on the window, or paste
  it. A summary of everything it would use is shown first, and missing skills can
  be installed from there;
- talk to Claude on the **Agent** panel, beside the flow. It works as Claude Code
  does in an editor: `/` for commands
  and skills, `@` for a file, a mode button (Manual, Accept edits, Plan mode,
  Auto; Shift+Tab changes it), a gauge of how full the conversation is, and your
  past conversations for that folder. Claude asks before it changes anything
  unless you let it edit on its own;
- on Windows, speak instead of typing: the microphone beside **Send** opens
  Windows voice typing. FlowAgent never records; Windows turns your speech into
  text under your own speech settings;
- build a flow from ready-made steps (writing or reviewing code, searching the
  web, working with files, working in parallel, asking for your approval), or
  describe what you want, on the empty canvas or through **Create with
  Claude**: pick the connectors it may use, and Claude plans the steps, picks a
  model and how much each thinks, splits separate work into steps that run side
  by side, and looks for skills on GitHub. It is told the connectors' names,
  never their settings or keys. Nothing is installed or run until you approve;
- let a step use **helper agents** for many small jobs at once. It costs more.
  They show under the step while it runs, with what each is doing, and you can
  read each one's task and answer afterwards;
- join steps the way n8n does: press **+** on a step for the next one, drag from
  it to another step, put a step into a line or cut it, and select several
  (Ctrl+A, Ctrl+click, or Shift and drag a box) to move, delete or **Merge**
  them. A line hands the answer along: it writes `{{step.output}}` into the
  next step, where you can see and move it;
- change the open flow by saying what you want different on the **Agent** panel
  (Ctrl+E goes to its box). You see the steps it would add, remove or change,
  and anything it newly allows, before you press **Apply changes**; Undo takes
  it back. It cannot add connectors or raise the spending limit;
- follow a conversation from claude.ai or the Claude app with **Remote
  Control**. FlowAgent asks before it turns this on;
- add another flow into the open one, either as steps you join yourself or as
  **one step**: a single card with the flow inside, which you connect like any
  other. Double-click it to see or change its steps;
- star a flow to keep it under **Favorites**, on Home and in the list of steps;
- give the canvas the room: the menu at the left folds down to its pictures (the
  button at its foot, and it stays as you left it), the list of steps folds away,
  and so does the panel at the right, which can be dragged wider or narrower. It
  shows Claude, and a step's settings while you have one chosen;
- see the flow as boxes from **Start** to **Notify you**, or as a plain list
  that works well from the keyboard;
- set each step's model, how much it thinks and its mode, and add skills and
  connectors to it;
- add a connector (an MCP server) from six ready-made ones (Context7, a separate
  browser, GitHub, Linear, Stripe, Sentry), from pasted text, or from the ones
  Claude Code already has. Its keys go to your system's password store, not into
  the flow;
- see each step's model and connectors as cards hanging under it on the canvas,
  like n8n: each says what it is for and whether it answers, and one that is not
  ready is red with a **Connect** button in the line that says what the flow
  uses. They can be hidden under **View**. When Claude plans a flow it puts a
  step that asks you first before anything that sends, posts or deletes;
- search GitHub for skills, read every file, then install them for one folder or
  for all your projects;
- have skills found for a step: press the search button under it, or ask on the
  **Agent** panel. A small model reads each `SKILL.md` and keeps only those that
  fit, instead of matching words. They appear on the step as dashed names; press
  one to read why it was picked and what to watch for. Nothing is installed
  until you approve it;
- run a flow, follow it under **Logs**, where each running step says what it is
  doing, pause for your approval, copy or save the answer under **Results**
  (formatted, or as the Markdown it was written in, and in a larger window to
  read), and look at past runs under **History**;
- see for each step what it was given as well as what it answered;
- after a run fails or is stopped, press **Run again from** the step: finished
  steps that have not changed keep their results, so you do not pay for them
  twice. Changing an input, a permission, a connector or the folder runs every
  step again, and changes to the files in the folder are not noticed, so use
  **Run again** when they matter;
- on **Runs**, search and filter every past run, give one a name and a note, and
  delete one, several or all of them;
- be told when a run ends: a message slides in from the top of the window, and
  the system shows one too when FlowAgent is not in front;
- connect GitHub once (make a token there, paste it in Settings) and publish a
  flow as a secret or public Gist, to send as a link. You read the exact text
  first, and the token stays in your system keychain;
- schedule it to run every day, every week or every few hours.

**Share** puts the whole flow on your clipboard as markdown, ready to send, or
saves it as a file. Skills installed through FlowAgent are written into the file
with the exact commit they came from, so whoever receives it can install the same
ones.

**Settings** holds the theme, text size and spacing, the working folder, Claude
Code, GitHub and a developer mode that adds the technical settings of a flow,
in sections you can jump between. **Help** (F1) is a page you can search: how
to start, answers to "How do I…", the words the app uses and the keys.
Everything can be done from the keyboard. Work that was not saved is offered
back the next time.

## Other models

A step uses Claude unless its model says otherwise. Put the provider and a colon
in front of the model name:

```yaml
- id: draft
  type: agent
  model: ollama:qwen2.5-coder     # runs on your own computer, costs nothing
  prompt: "Write a short summary of {{inputs.topic}}"
```

A name with no prefix is Claude, so every older flow works as before.

| Prefix | What runs it | What you need |
|---|---|---|
| `gemini:` | Google's Gemini CLI | the CLI, installed and signed in |
| `codex:` | OpenAI's Codex CLI | the CLI, installed and signed in |
| `ollama:`, `lmstudio:`, `local:` | A server on your computer (or your network) | the server running; no key |
| `openai:`, `anthropic:`, `openrouter:`, `deepseek:`, `groq:`, `mistral:` | The provider's API | an API key |

Set them up in the app, on **Settings > Other models** (the model list of a step
ends with **Add other models…**, which goes there). Each provider is a tile with
its logo and one word on its state (**Ready**, **Needs a key**, **Not
installed**...), in three groups: programs with their own sign-in, models on your
computer, and companies with an API key. Choose a tile and it opens under its
group. There you save a key, change a server's address, press **Find models** to
list what the server has, and press **Test this model**, which asks it to use
one tool and says whether it did it properly, wrote the call out as text, or only
answered. Small local models are often poor at using tools, and this is how you
find out before a flow depends on them. The models you find appear in the model
list of every step, under the provider's logo. A step that names a provider you
have not set up shows a red card on the canvas, and pressing it takes you to the
tile.

For the servers and API providers FlowAgent runs its own agent loop (the
`flow-agent` crate). It can read, write and edit files, search, run commands and
fetch pages, and it can use the flow's connectors. It keeps to the step's
permissions as Claude steps do: a tool the step does not allow is refused and
shown as a warning. Local models cost nothing; for the others it counts tokens
against a price list, and the spending limits above apply.

Keys are kept in your system's password store and are never sent to the app's
window or written to a log. A key in an environment variable (`OPENAI_API_KEY`,
`ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY`, `DEEPSEEK_API_KEY`, `GROQ_API_KEY`,
`MISTRAL_API_KEY`) is used when none is saved. A server that needs a key is only
reached over `https`, except on your own computer.

Not yet tried for real: Gemini CLI and Codex CLI (written from their
documentation and tested against stand-in programs), and any provider's live
service (tested against a fake server). Chat on the Agent panel still uses
Claude only. Please open an issue if a provider does not behave.

## Token saver

Off until you turn it on, on Settings under **Claude Code**. It is
[TokenEconomizer](https://github.com/microsoft/TokenEconomizer), open-source
code from Microsoft (MIT). FlowAgent downloads one fixed version, under 1 MB, and
needs Python 3.10 or newer to run it.

While it is on, its Python runs beside Claude in chats and in runs you start. It
reads Claude's logs of those sessions, keeps short facts about your project, and
steps in when Claude goes round in circles. Now and then it makes a small call
of its own with the reading model. What it learns stays in FlowAgent's data
folder, and **Remove** deletes it. It does not run in scheduled runs, with your
own Claude Code setup, or for the judges inside a flow.

Microsoft measured 18–31% fewer tokens on repeated coding tasks with all three
of its parts. FlowAgent uses two, so expect less, and nothing at first.

## Command line

```sh
cargo install --path crates/flowagent-cli
flowagent check examples/flows/hello.md
flowagent run examples/flows/hello.md --input topic="desktop apps"
```

## Past runs and schedules

```sh
flowagent history                 # recent runs, from the app and the command line
flowagent history <id>            # one run, step by step
flowagent schedule add flow.md --daily 09:00 --input topic=news
flowagent schedule add flow.md --weekly mon@09:00
flowagent schedule add flow.md --every-hours 4
flowagent schedule list
flowagent schedule remove <id>
```

Schedules use your system's own scheduler: Task Scheduler on Windows, launchd on
macOS, crontab on Linux. A schedule keeps a copy of the flow, so changing the
file later does not change what runs on its own. The computer has to be on and
you have to be signed in. A flow with a checkpoint can only be scheduled with
`--auto-approve`.

Run history is kept on your computer, with the inputs and every step's output.
Only the newest 500 runs are kept. Set `FLOWAGENT_DATA` to choose where.

## Skills

```sh
flowagent skills search pdf                      # repositories, most trusted first
flowagent skills list anthropics/skills          # what a repository holds
flowagent skills install anthropics/skills pdf   # into your own skills folder
flowagent skills install owner/repo --all --project   # into this project
flowagent skills install --flow shared.md        # everything a flow requires
flowagent skills installed
flowagent skills remove pdf
```

Before installing, FlowAgent shows what each skill can do. Skills that run
commands or give themselves tools need `--allow-risky`: an installed skill is
also used by your everyday Claude Code, where FlowAgent's limits do not apply.
This check reads the files for known patterns. It cannot tell you that a skill
is safe, so read skills from people you do not know.

Every install records the commit it came from. `remove` and `--force` only
touch skills FlowAgent installed.

GitHub allows a limited number of anonymous requests. To raise the limit, set
`GITHUB_TOKEN`, or save a token in the app under Settings. A saved token is kept
in your system keychain, and the command line uses it too. On Linux that needs a
secret service such as GNOME Keyring.

## A flow file

````markdown
---
flowagent: 1
name: Explain and check
inputs:
  topic: { type: text, required: true }
permissions: []        # tools the flow may use, such as Read or Bash(git log *)
budget_usd: 0.50       # the run stops spending here
---
Anything here is notes for people.

```flow
nodes:
  - { id: write, type: agent, model: sonnet, prompt: "Explain {{inputs.topic}}" }
  - { id: check, type: agent, model: haiku, prompt: "Find mistakes in:\n{{write.output}}" }
edges:
  - write -> check
```
````

- `{{inputs.name}}` is a value you give when running.
- `{{step.output}}` is the result of an earlier step.
- `skills: [name]` on a step uses a skill from `.claude/skills` in the working
  folder or in your home folder.

## Step settings

An `agent` step can also say how it works:

| Key | Meaning |
|---|---|
| `effort` | How much it thinks: `off`, `low`, `medium`, `high`, `xhigh` or `max`. Not every model can switch it off |
| `mode: plan` | Writes a plan and waits for your yes, then carries it out using only what the flow allows. The command line needs `--auto-approve` |
| `mode: auto` | Claude chooses its own tools. It can do more than the flow lists |
| `browser: true` | Uses your Chrome through the Claude in Chrome extension, signed in as you |
| `helpers: true` | May start helper agents, which have only the step's own tools and cannot start helpers of their own. An auto step can do this anyway |

Left out, a step is in safe mode: it uses only what the flow allows.

## Step types

| Type | What it does |
|---|---|
| `agent` | One Claude Code run with its own model, skills and MCP servers |
| `split` | Hands the same task to several steps (`mode: same`), or writes a different assignment for each (`mode: divide`) |
| `debate` | Participants take turns, each in its own conversation, until a judge finds they agree or `max_rounds` is reached |
| `merge` | Turns several results into one: `combine`, `pick_best` or `vote` |
| `loop` | Repeats its own steps until the `until` condition is met or `max_iterations` is reached |
| `checkpoint` | Waits for approval. The app asks you; the command line refuses such a flow unless you pass `--auto-approve` |
| `flow` | Holds the steps of a whole flow and runs them once. What its last step says is its answer |

The app calls `merge`, `loop` and `checkpoint` **Combine**, **Repeat** and
**Pause for me**. The file keeps its own words.

The steps of a `flow` step are written inside it, so the file still travels on
its own:

```yaml
- id: research
  type: flow
  description: Looks things up and sums them up
  body:
    nodes:
      - { id: find, type: agent, prompt: "Find facts about {{inputs.topic}}" }
      - { id: sum, type: agent, prompt: "Sum up {{find.output}}" }
    edges:
      - find -> sum
```

Inside a loop, `{{loop-id.output}}` is the previous round's result and
`{{loop-id.feedback}}` is what the judge asked to improve.

Judges and dividing splits run on Haiku or the model you name, with no tools.

See [examples/flows](examples/flows) for each of these.

## Connectors (MCP servers)

A flow declares its servers, and each step lists the ones it may use:

```yaml
requires:
  mcp:
    - name: github
      config:
        type: http
        url: https://api.githubcopilot.com/mcp/
        headers: { Authorization: "Bearer ${GITHUB_PAT}" }
```

```yaml
nodes:
  - { id: issues, type: agent, mcp: [github], prompt: "List the open issues" }
```

A step may use every tool of the servers it lists. To narrow that, name the
tools under `permissions`, such as `mcp__github__list_issues`.

A key is written as `${NAME}`. The app keeps the value you type in your system's
password store, tied to the exact settings you typed it for, so a flow that
sends the same name somewhere else gets nothing. A name with no saved value is
read from your environment. **Set keys** on a connector enters or replaces
them, which is also how you give a flow from someone else your own. Removing a
connector from a flow leaves its keys in the password store.

**Test** in the app starts a server through Claude Code and says whether it
answered. Nothing is sent to Claude.

## Programs from GitHub

A step does not have to do everything with prompts. When you describe a flow,
Claude may name a job that a public program already does well, such as finding
leads or checking a domain. FlowAgent then looks on GitHub itself:

1. It searches for repositories and reads each README. A cheap model with no
   tools says whether a repository fits and writes down its setup and run
   lines from what the repository itself says. Everything in a README is
   treated as text to judge, never as instructions.
2. You see, before anything is downloaded: the repository, the exact commit,
   how many files, what the README says, each setup line with how FlowAgent
   judges it, and the line that starts it. You tick the ones you want.
3. Adding a program downloads that one commit and runs its setup lines one at a
   time, with no shell. A usual install step (`pip install -r requirements.txt`,
   `npm install`, `cargo build`) runs. An unusual one needs your extra tick.
   Programs such as `curl`, `sudo`, `bash` or `powershell`, and anything
   that leaves the program's folder, are never run.
4. The flow file carries the program, so sharing the `.md` shares the idea:

```yaml
requires:
  tools:
    - name: lead-finder
      repo: someone/lead-finder
      ref: 0123456789abcdef0123456789abcdef01234567   # a whole commit
      about: Finds local businesses
      setup: ["python -m venv .venv", "pip install -r requirements.txt"]
      run: python find.py
      env: [LEADS_KEY]
nodes:
  - { id: find, type: agent, tools: [lead-finder], prompt: "Find leads near {{inputs.area}}" }
```

Whoever opens the flow reads the same page and adds the program themselves.
A step never runs it with a shell: FlowAgent serves it to the step as a
connector, starts it in its own folder with a fixed shape of command
(`python script.py`, `node script.js`, `npm start`), cuts its output, and
leaves your other saved keys out of its environment. Only the variables the
flow names are handed over, from the keychain, and never to the window.
`flowagent tools list FLOW` and `flowagent tools install FLOW` do the same
from the command line.

Honest limits: this has only been tried against fake repositories. A README
that is vague gives a vague setup, and a program can still do whatever its own
code does with your files once it runs, so add one only if you would run it
yourself.

## Why it is cheap

Each step runs without your plugins, hooks, MCP servers or other skills (the
token saver, if you turn it on, is the one exception), with a
short system prompt, and gets only the tools and skills the flow asks for. A
step with no tools starts at under 1,000 input tokens. The same request in a
heavily customised Claude Code took about 74,000.
See [the measurements](docs/spikes.md).

## Safety

A flow from someone else is a program that can spend your money and, with
permissions, act on your computer.

- On the Agent panel, Claude reads and searches the folder on its own,
  read-only commands included. In Manual mode, the one it starts in, it asks
  before it changes anything or looks outside the folder. The folder's `.claude` settings are never loaded and
  its skills are given no permissions of their own; its `CLAUDE.md` is passed on
  as notes. "Use my Claude Code setup" brings your own settings, with whatever
  they already allow.
- While Remote Control is on, whoever is signed in to your claude.ai account can
  send messages to that conversation and approve what Claude does in the working
  folder, and the conversation goes through claude.ai. It is off until you turn
  it on, and ends when you turn it off, start a new conversation or close the
  app.
- Nothing runs until you confirm. The command line prints a summary of what the
  flow uses; the app shows it when you open a flow and again before a run.
- A safe step can only use the tools listed in `permissions` and those of its
  connectors. There is no mode that skips permission checks.
- An auto step can do more than the flow lists, and a browser step acts on
  websites as you. Both are shown in red, and the app asks you to tick a box
  before it runs or schedules them.
- An MCP server is a program started on your computer, or an address the flow
  sends text to. Its settings can read your environment variables with
  `${NAME}`, including secrets. The summary shows every server in full and
  names those variables.
- A program from GitHub is code written by someone else that runs as you.
  FlowAgent pins it to one commit, shows its setup lines first, never runs
  some of them, and starts it without a shell and without your other keys, but
  it cannot make a program you add harmless.
- Skills cannot give themselves more: their hooks, `allowed-tools` and
  `!\`command\`` lines are switched off.
- With the token saver on, Claude Code's hooks are allowed so that the saver's
  can run. Its are the only ones loaded: your settings and the folder's are
  still left out, and skills' hooks are still removed. It is third-party code
  that runs as you.
- `@file` in a prompt does not attach the file.
- Steps are not given your git status, memory notes or `CLAUDE.md` files. They
  do know the working folder's path, your operating system and the date.
- Claude Code also tells every step your account email. FlowAgent tells steps
  never to repeat or send it, but that is an instruction, not a block. Do not
  give web or MCP access to a flow you do not trust.
- `Read`, `Write`, `Bash` and web tools are not limited to the working folder.
  Read the whole file before allowing them.
- Nothing is sent to GitHub unless you press Publish, and only the text you were
  shown. The token it uses is kept in the system keychain; the window can ask
  whether there is one, and never reads it back. The app opens only pages on
  github.com and gist.github.com.

## Where it is going

Ideas we would like help with. None is promised.

- Using it on macOS and Linux. The installers are built there, but nobody has
  tried them yet.
- Trying the other-model support against real installs of Gemini CLI, Codex CLI and
  local servers, and fixing what that shows.
- More example flows.

## Contributing

Pull requests are welcome.

1. Fork the repository and clone your fork.
2. Make a branch: `git checkout -b my-change`.
3. Make the change, with a test.
4. Run `cargo test`, then `npm test` and `npm run build` in `app`.
5. Push the branch and open a pull request that says what changed and why.

Where the code is:

| Folder | What is in it |
|---|---|
| `app/` | The desktop app: React in `src`, Tauri in `src-tauri` |
| `crates/flow-core` | The flow file format and its checks |
| `crates/flow-runner` | Runs a flow on Claude Code, Gemini CLI or Codex CLI |
| `crates/flow-agent` | Turns an API key or a local model into an agent that can use your computer |
| `crates/flow-app` | History, schedules and drafting |
| `crates/skill-hub` | Finds and installs skills |
| `crates/flowagent-cli` | The `flowagent` command |
| `examples/` | Flows to learn from |

[CONTRIBUTING.md](CONTRIBUTING.md) has the rules a change must keep.

## License

[MIT](LICENSE)

The app's icons are [Solar](https://www.figma.com/community/file/1166831539721848736)
by 480 Design ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Brand
logos belong to their owners; see [app/src/assets/ICONS.md](app/src/assets/ICONS.md).
FlowAgent is not made or endorsed by Anthropic.
