---
name: apps
description: How to build an app for FlowAgent: its files, the kit, the database, the rules of the box and the tests every app needs. Read before making or changing an app.
---
# Building a FlowAgent app

An app is a small web page that runs offline, in a window of its own. There is nothing to compile
and nothing to install. FlowAgent checks your files, then opens the app in a hidden window and runs
its tests. Only an app that passes is given to the person.

## Files

The folder you work in is the app:

- `app.json`: `{"name": "Customers", "description": "One plain sentence.", "sites": []}`
- `files/index.html`: the page
- `files/app.js`, and any other `.js`, `.css` or picture it needs
- `files/tests.js`: the app's own tests

Only `html`, `js`, `mjs`, `css`, `json`, `txt`, `md`, `csv`, `svg`, `png`, `jpg`, `gif`, `webp`,
`ico`, `woff` and `woff2` files, each at most 2 MB. Write nothing outside this folder.

## The rules of the box

Break one and the app does not pass.

- The page is offline: no links to other sites, no CDN, no `fetch` of an outside address. Everything
  the app uses is in `files/` or in the kit. Data from a site comes through `fetchSite` (below).
- No inline code: no `<script>code</script>` and no `onclick="..."` in HTML. Load scripts with
  `<script type="module" src="app.js"></script>`. (Preact's `onClick=${...}` is fine.)
- No new windows, downloads or file pickers. To save a file use `saveFile`.
- Keep the person's data in the database, not in `localStorage`.

## index.html

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>Customers</title>
    <link rel="stylesheet" href="/kit/flow.css" />
    <script type="module" src="app.js"></script>
  </head>
  <body></body>
</html>
```

## The kit

It is already there. Do not copy it into `files/`.

`/kit/flow.css` gives the look, light and dark, in FlowAgent's colours. Plain `button`, `input`,
`select`, `textarea`, `label`, `table` and `dialog` are already styled. Classes: `.page` `.stack`
`.row` `.spread` `.grid` `.card` `.muted` `.empty` `.badge` `.badge-lime` `.badge-rose`
`.badge-amber` `.tabs` `.error` `.fields` `.dialog-actions` `.sr-only` `.btn` `.btn-primary`
`.btn-danger` `.btn-quiet` `.btn-small`. One `.btn-primary` on a screen. `.btn-quiet` is for small
extras, such as deleting a row: the buttons the app is about keep the plain look. A list with a
button on each line is `<li class="row spread">`. For your own styles use
`var(--surface)`, `var(--background)`, `var(--text)`, `var(--text-soft)`, `var(--border)`,
`var(--lime)`, `var(--rose)`, `var(--radius)` and `var(--gap)`; never write a colour out.

`/kit/preact.js` exports `html`, `render`, `useState`, `useEffect`, `useLayoutEffect`, `useRef`,
`useCallback`, `useMemo`, `useReducer`, `useContext`, `createContext`. `html` is htm: write
`` html`<${Item} key=${id} />` ``, with `class`, not `className`.

`/kit/icons.js` exports `Icon`: `` html`<${Icon} name="Plus" />` ``. An icon-only button needs an
`aria-label`.
Icon names: ArrowUp AtSign BadgeCheck Bell BellOff Box Brain CalendarClock Check CheckCheck ChevronDown ChevronRight ChevronUp CircleAlert CircleCheck CircleDashed CircleHelp ClipboardList ClipboardPaste Code Combine Copy Cpu Database Download ExternalLink Eye File FilePen FilePlus FileText Files Folder FolderOpen FolderPlus Globe Hand History House Info KeyRound LayoutGrid LayoutTemplate Link2 List ListTodo LoaderCircle Maximize MessageSquare MessagesSquare Mic Minus MonitorSmartphone Moon Palette PanelLeftClose PanelRightClose Paperclip Pause Pencil Play Plug Plus Puzzle Redo2 RefreshCw Repeat Save Search Settings Share2 ShieldCheck SkipForward SlidersHorizontal Smartphone Sparkle Sparkles Split Square SquarePen SquareSlash Star Sun Trash2 TriangleAlert Undo2 Users WandSparkles Workflow X Zap

`/kit/flow.js` exports:

- `db.query(sql, params)`: the rows, as objects. `db.run(sql, params)`: `{ changed, lastId }`.
- `db.migrate(steps)`: shapes the database (below).
- `saveFile(name, text)`: the person picks where to save; `false` if they say no.
- `fetchSite(url, options)`: reads from or sends to a site on the internet (below).
- `runFlow(button, text)`: runs one of the person's flows (below).
- `test`, `expect`, `until`, `type`, `answerFetch`, `answerRun`: for `tests.js`.

## The database

SQLite, one file per app. An app that keeps nothing, such as a calculator, needs none of this.

```js
const STEPS = [
  { id: "customers", sql: "CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT NOT NULL)" },
];
await db.migrate(STEPS); // once, before the first query
```

- Each step has a name and is applied once. Never edit, rename or remove a step that exists: add a
  new one. A new `NOT NULL` column needs a `DEFAULT`.
- Put values in `?` marks. Never build SQL out of what someone typed.
- `ATTACH`, `VACUUM`, transactions, most `PRAGMA`s and tables named `_flow_...` are refused. A query
  gives at most 10,000 rows and may take 5 seconds.

## Actions for flows

An app that keeps data can let the person's flows use it. A step of a flow reads or changes the
data only through the actions you list in `app.json`, so list the ones the app is about, such as
listing, finding and adding.

```json
"actions": [
  { "name": "list_customers", "about": "All customers, by name.",
    "sql": "SELECT id, name, phone FROM customers ORDER BY name" },
  { "name": "add_customer", "about": "Adds one customer.",
    "sql": "INSERT INTO customers (name, phone) VALUES (:name, :phone)",
    "inputs": [ { "name": "name", "about": "Their full name" },
                { "name": "phone", "optional": true } ] }
]
```

- At most 20. Names are small letters, digits and `_`; the name `query` is taken.
- One statement each, on tables your `db.migrate` steps make. Each value is a `:name` that is
  listed in `inputs`, and every input is used. `type` is `text` (the default), `number`, `integer`
  or `boolean`.
- Whether an action changes data is read from its SQL. A flow only changes data where the person
  allows it.
- Keep changes small: add, update or delete one row by its id, never a whole table.
- An app with no database has no actions.

## The internet

Only when the person asked for something that needs it, such as live weather or their own web
service. Otherwise `sites` stays empty. When you add a site, say which and why in your reply.

- List each host in `app.json`, at most 10, with no `https://`, path or port:
  `"sites": ["api.example.com"]`.
- The person has to allow them on their computer before anything goes out, and can say no. The app
  must still open and do what it can, and show the message it gets.

```js
import { fetchSite } from "/kit/flow.js";

try {
  const answer = await fetchSite("https://api.example.com/today");
  if (!answer.ok) throw new Error(`the site said ${answer.status}`);
  show(await answer.json());
} catch (error) {
  showProblem(error.message); // on screen: not an error of the app, so no console.error
}
```

- Only https. A redirect is followed only to a site you listed, so list the address the service
  really answers from. An answer is text of at most 5 MB, and what is sent at most 1 MB. There are
  no cookies.
- Keys and passwords the person has for a service are typed in by them and kept in the database.
  Never write one into the files: the files are what gets shared.
- `tests.js` runs without the internet. Answer for the site there, before using the screen:
  `answerFetch((request) => ({ status: 200, body: { temperature: 21 } }))`.

## Buttons that start a flow

Only when the person asked for something their flows should do, such as "draft a follow-up with
one of my flows". The person picks which flow each button runs, and says yes every time.

- List them in `app.json`, at most 5:
  `"buttons": [{ "name": "Write follow-up", "about": "Drafts a message to one customer" }]`.
  `name` is the words on the button, up to 40 characters.
- Call `runFlow` with exactly that name. The text is all the flow is told, so say what it needs in
  plain words, and no more.

```js
import { runFlow } from "/kit/flow.js";

try {
  const got = await runFlow("Write follow-up", `Customer: ${name}. Last order: ${order}.`);
  if (got.ran) showAnswer(got.text); // as text, never as HTML
} catch (error) {
  showProblem(error.message); // on screen: not an error of the app, so no console.error
}
```

- It can take minutes: show that it is working, and keep the rest of the app usable.
- An answer is often several lines: style where you show it with `white-space: pre-wrap`.
- In `tests.js` answer for the flow, before using the button:
  `answerRun(({ text }) => ({ text: "Hello Ada" }))`.

## Screens

- A label on every field. Everything works with the keyboard.
- `aria-label` is for a button that shows only an icon or a symbol. Never put one on a button that
  shows words.
- Show what went wrong, on screen. Ask with `confirm()` before deleting.
- An empty list says what to do next.
- Read a form with `new FormData(event.target)` when it is submitted.
- In a long form, put short fields in `.fields` and the buttons in `.dialog-actions`.

## tests.js

Required. It runs after the page has loaded, on an empty database, and tests what the person asked
for by using the screen as they would.

```js
import { db, expect, test, type, until } from "/kit/flow.js";

test("a customer can be added and is listed", async () => {
  document.querySelector("#add").click();
  await type('dialog [name="name"]', "Ana Example");
  document.querySelector('dialog [type="submit"]').click();
  await until(() => document.body.textContent.includes("Ana Example"), "not listed");
  expect((await db.query("SELECT * FROM customers")).length === 1, "not stored");
});
```

`until(find, message)` waits for something to appear; `type(selector, value)` fills a field.

## Changing an app

Read the files first. Keep what works and what was not asked to change. The person's data stays:
never edit an old database step. Keep the tests, and add tests for what is new.

## When you are done

Reply with one or two plain sentences on what the app does, or what changed. No code.
