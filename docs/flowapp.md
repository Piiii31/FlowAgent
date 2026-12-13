# The `.flowapp` file

What **Share** writes and **Add from a file** reads. It is a zip file that holds
one app.

## What is inside

| Entry | What it is |
|-------|------------|
| `flowapp.json` | Which app this is, and what it has been |
| `app.json` | The app's name and what it asks for |
| `files/` | The app's pages, code and pictures |
| `data.db` | Its SQLite database. Only there when the sender ticked **Include my data** |

A file with anything else in it is refused whole.

### flowapp.json

```json
{ "format": 1, "family": "9f2c…", "lineage": ["4be1…", "c07a…"] }
```

- `format` is `1`. A higher number is refused with a request to update
  FlowAgent.
- `family` is the same for every copy of one app.
- `lineage` holds one SHA-256 for each thing the app has been, oldest first. It
  is taken over `app.json` (without `version`) and every file under `files/`.

This is how FlowAgent tells that a file is an update of your copy, an older one,
or a copy that changed separately from yours.

### app.json

```json
{
  "name": "Customers",
  "description": "Keeps each customer and their notes.",
  "version": 3,
  "sites": ["api.example.com"],
  "actions": [
    { "name": "list_customers", "about": "All customers.",
      "sql": "SELECT id, name FROM customers ORDER BY name" }
  ],
  "buttons": [{ "name": "Write follow-up", "about": "Drafts a message." }]
}
```

- `sites`: hosts the app wants to reach, at most 10. Listing one allows nothing.
- `actions`: what a step of a flow may do with the data, at most 20.
- `buttons`: buttons that may ask to run a flow, at most 5.

The guide Claude builds from, [SKILL.md](../crates/flow-app/builtin/apps/SKILL.md),
describes each of these and the functions an app can call.

### files/

`files/index.html` and `files/tests.js` must be there. Only `html`, `js`, `mjs`,
`css`, `json`, `txt`, `md`, `csv`, `svg`, `png`, `jpg`, `jpeg`, `gif`, `webp`,
`ico`, `woff` and `woff2` files are accepted.

## Limits

- The whole file: 120 MB, and 200 entries.
- The app: 100 files, 2 MB each, 8 MB together, folders at most 6 deep.
- The data: 100 MB.
- A name in the zip is refused if it could be written somewhere else or read
  differently from how it looks: `..`, a drive letter or `\`, a Windows device
  name, a leading or trailing dot or space, a mark that turns text around, two
  names that differ only in capitals, or a link.

## What never travels

Your yes to an app's sites, the flows you picked for its buttons, its browser
storage and its earlier versions stay on your computer.

## What happens when one is added

It is unpacked aside and checked, and you see its name, files, sites and whether
it holds data. It joins your apps only when you say so, and none of its code runs
until you press **Open**. Adding it in place of your copy keeps your data, keeps
the version you had, and forgets your yes to its sites and your choice of flows.
