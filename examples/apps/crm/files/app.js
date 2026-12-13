import { db, saveFile } from "/kit/flow.js";
import { html, render, useCallback, useEffect, useRef, useState } from "/kit/preact.js";
import { Icon } from "/kit/icons.js";

// Shipped steps are never edited; a change to the database is a new step.
const STEPS = [
  {
    id: "customers",
    sql: `CREATE TABLE customers (
      id INTEGER PRIMARY KEY,
      name TEXT NOT NULL,
      company TEXT NOT NULL DEFAULT '',
      email TEXT NOT NULL DEFAULT '',
      phone TEXT NOT NULL DEFAULT '',
      stage TEXT NOT NULL DEFAULT 'lead',
      last_contacted TEXT,
      notes TEXT NOT NULL DEFAULT ''
    )`,
  },
];

const STAGES = { lead: "Lead", talking: "Talking", won: "Won", lost: "Lost" };
const BADGES = { lead: "", talking: "badge-amber", won: "badge-lime", lost: "badge-rose" };
const EMPTY = { name: "", company: "", email: "", phone: "", stage: "lead", last_contacted: "", notes: "" };

function csv(rows) {
  const cell = (value) => {
    let text = String(value ?? "");
    // A spreadsheet would run a cell that starts like a formula.
    if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`;
    return `"${text.replaceAll('"', '""')}"`;
  };
  const names = Object.keys(EMPTY);
  return [names.join(","), ...rows.map((row) => names.map((n) => cell(row[n])).join(","))].join("\r\n");
}

function Editor({ customer, onClose, onSaved }) {
  const dialog = useRef(null);
  const [error, setError] = useState("");
  useEffect(() => dialog.current.showModal(), []);

  async function save(event) {
    event.preventDefault();
    // Read from the form itself: it is what the person sees.
    const typed = new FormData(event.target);
    const names = Object.keys(EMPTY);
    const row = names.map((n) => String(typed.get(n) ?? "").trim());
    if (!row[names.indexOf("name")]) return setError("Give the customer a name.");
    const spoke = names.indexOf("last_contacted");
    row[spoke] ||= null;
    try {
      if (customer.id) {
        await db.run(`UPDATE customers SET ${names.map((n) => `${n} = ?`).join(", ")} WHERE id = ?`, [...row, customer.id]);
      } else {
        await db.run(`INSERT INTO customers (${names}) VALUES (${names.map(() => "?")})`, row);
      }
      onSaved();
    } catch (problem) {
      setError(problem.message);
    }
  }

  const field = (name) => ({ name, defaultValue: customer[name] ?? "" });

  return html`<dialog ref=${dialog} onClose=${onClose} aria-labelledby="editor-title">
    <form onSubmit=${save} novalidate>
      <h2 id="editor-title">${customer.id ? "Edit customer" : "New customer"}</h2>
      ${error && html`<p class="error" role="alert">${error}</p>`}
      <label>Name<input ...${field("name")} autofocus /></label>
      <div class="fields">
        <label>Company<input ...${field("company")} /></label>
        <label>Email<input type="email" ...${field("email")} /></label>
        <label>Phone<input type="tel" ...${field("phone")} /></label>
        <label>Where they stand
          <select name="stage">
            ${Object.entries(STAGES).map(
              ([key, name]) => html`<option value=${key} selected=${key === customer.stage}>${name}</option>`,
            )}
          </select>
        </label>
        <label>Last spoke<input type="date" ...${field("last_contacted")} /></label>
      </div>
      <label>Notes<textarea ...${field("notes")}></textarea></label>
      <div class="dialog-actions">
        <button type="button" class="btn-quiet" onClick=${() => dialog.current.close()}>Cancel</button>
        <button type="submit" class="btn-primary">Save</button>
      </div>
    </form>
  </dialog>`;
}

function App() {
  const [rows, setRows] = useState(null);
  const [search, setSearch] = useState("");
  const [stage, setStage] = useState("");
  const [editing, setEditing] = useState(null);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try {
      setRows(await db.query("SELECT * FROM customers ORDER BY name COLLATE NOCASE"));
    } catch (problem) {
      setError(problem.message);
    }
  }, []);
  useEffect(() => {
    db.migrate(STEPS).then(load, (problem) => setError(problem.message));
  }, [load]);

  if (error) return html`<main class="page"><p class="error" role="alert">${error}</p></main>`;
  if (!rows) return html`<main class="page"><p class="muted">Opening…</p></main>`;

  const words = search.trim().toLowerCase();
  const shown = rows.filter(
    (row) =>
      (!stage || row.stage === stage) &&
      (!words || `${row.name} ${row.company} ${row.email}`.toLowerCase().includes(words)),
  );
  const count = (key) => rows.filter((row) => row.stage === key).length;

  async function remove(row) {
    if (!confirm(`Delete ${row.name}? This cannot be undone.`)) return;
    await db.run("DELETE FROM customers WHERE id = ?", [row.id]);
    await load();
  }

  return html`<main class="page">
    <header class="row spread">
      <h1>Customers</h1>
      <div class="row">
        <button onClick=${() => saveFile("customers.csv", csv(shown))} disabled=${!shown.length}>
          <${Icon} name="Download" /> Export
        </button>
        <button class="btn-primary" onClick=${() => setEditing(EMPTY)}>
          <${Icon} name="Plus" /> Add customer
        </button>
      </div>
    </header>

    <section class="grid stats" aria-label="How many at each stage">
      ${Object.entries(STAGES).map(
        ([key, name]) => html`<div class="card"><strong>${count(key)}</strong><span class="muted">${name}</span></div>`,
      )}
    </section>

    <div class="row filters">
      <input type="search" aria-label="Search customers" placeholder="Search name, company or email"
        value=${search} onInput=${(event) => setSearch(event.target.value)} />
      <select aria-label="Show only one stage" value=${stage} onChange=${(event) => setStage(event.target.value)}>
        <option value="">Every stage</option>
        ${Object.entries(STAGES).map(([key, name]) => html`<option value=${key}>${name}</option>`)}
      </select>
    </div>

    ${shown.length
      ? html`<div class="card table-card">
          <table>
            <thead>
              <tr><th>Name</th><th>Company</th><th>Contact</th><th>Stage</th><th>Last spoke</th><th><span class="sr-only">Actions</span></th></tr>
            </thead>
            <tbody>
              ${shown.map(
                (row) => html`<tr key=${row.id}>
                  <td>${row.name}</td>
                  <td>${row.company}</td>
                  <td>${[row.email, row.phone].filter(Boolean).join(", ")}</td>
                  <td><span class="badge ${BADGES[row.stage]}">${STAGES[row.stage]}</span></td>
                  <td>${row.last_contacted ?? "not yet"}</td>
                  <td>
                    <div class="actions">
                      <button class="btn-small btn-quiet" aria-label="Edit ${row.name}" onClick=${() => setEditing(row)}>
                        <${Icon} name="Pencil" />
                      </button>
                      <button class="btn-small btn-quiet" aria-label="Delete ${row.name}" onClick=${() => remove(row)}>
                        <${Icon} name="Trash2" />
                      </button>
                    </div>
                  </td>
                </tr>`,
              )}
            </tbody>
          </table>
        </div>`
      : html`<p class="card empty">${rows.length ? "Nobody matches that." : "No customers yet. Add your first one."}</p>`}
    ${editing &&
    html`<${Editor} customer=${editing} onClose=${() => setEditing(null)}
      onSaved=${() => (setEditing(null), load())} />`}
  </main>`;
}

render(html`<${App} />`, document.body);
