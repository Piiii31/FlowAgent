// What an app uses to reach its box. Everything goes to the app's own private
// address: there is no other way in or out.

async function ask(path, body) {
  const response = await fetch(path, { method: "POST", body: JSON.stringify(body) });
  if (!response.ok) throw new Error("this window cannot do that");
  const answer = await response.json();
  if (!answer.ok) throw new Error(answer.error);
  return answer;
}

/**
 * The app's own database (SQLite). `params` is a list for `?` marks, or an
 * object for `:name` marks.
 */
export const db = {
  /** The rows, each an object with the column names. */
  async query(sql, params) {
    return (await ask("/__flow/db", { op: "query", sql, params })).rows;
  },
  /** A change. Gives `{ changed, lastId }`. */
  async run(sql, params) {
    const { changed, lastId } = await ask("/__flow/db", { op: "run", sql, params });
    return { changed, lastId };
  },
  /**
   * Shapes the database. Each step is `{ id, sql }` and is applied once, by its
   * name: never change a step that has been shipped, add a new one.
   */
  async migrate(steps) {
    return (await ask("/__flow/db", { op: "migrate", steps })).applied;
  },
};

/** Lets the user save text to a file they choose. False if they cancelled. */
export async function saveFile(name, content) {
  return (await ask("/__flow/save", { name, content: String(content) })).saved;
}

let pretend;

/**
 * Reads from or sends to a site listed in `sites` in app.json, once the person
 * has allowed it. Only https, and a redirect is followed only between allowed sites. Like `fetch`, but
 * the body is text (an object is sent as JSON). Gives `{ status, ok,
 * contentType, text(), json() }`.
 */
export async function fetchSite(url, { method = "GET", headers = {}, body } = {}) {
  const plain = body == null || typeof body === "string" || body instanceof URLSearchParams;
  const request = {
    url: String(url),
    method,
    headers: Object.fromEntries(new Headers(headers)),
    body: body == null ? undefined : plain ? String(body) : JSON.stringify(body),
  };
  const got = pretend ? await pretend(request) : await ask("/__flow/fetch", request);
  const status = got.status ?? 200;
  const text = typeof got.body === "string" ? got.body : JSON.stringify(got.body ?? null);
  return {
    status,
    ok: status >= 200 && status < 300,
    contentType: got.type ?? "",
    text: async () => text,
    json: async () => JSON.parse(text),
  };
}

/** For tests.js: `fn(request)` answers `fetchSite` instead of the internet. */
export function answerFetch(fn) {
  pretend = fn;
}

let pretendRun;

/**
 * Asks FlowAgent to run the flow the person picked for a button listed in
 * `buttons` in app.json, telling it `text`. The person is asked first. Gives
 * `{ ran: true, text }` with the flow's answer, or `{ ran: false }` if they
 * said no.
 */
export async function runFlow(button, text = "") {
  const request = { button: String(button), text: String(text) };
  const got = pretendRun ? await pretendRun(request) : await ask("/__flow/flow", request);
  return got.ran === false ? { ran: false } : { ran: true, text: String(got.text ?? "") };
}

/** For tests.js: `fn({ button, text })` answers `runFlow` instead of a flow. */
export function answerRun(fn) {
  pretendRun = fn;
}

const tests = [];

/** A check of the app, run by FlowAgent after it is built. Put these in tests.js. */
export function test(name, run) {
  tests.push({ name, run });
}

export function expect(condition, message = "expected it to be true") {
  if (!condition) throw new Error(message);
}

/** Waits until `find()` gives something, for screens that draw after loading. */
export async function until(find, message = "it never appeared", limit = 3000) {
  const end = Date.now() + limit;
  for (;;) {
    const found = find();
    if (found) return found;
    if (Date.now() > end) throw new Error(message);
    await new Promise((done) => setTimeout(done, 50));
  }
}

/**
 * Fills a field the way a person would, then lets the screen catch up. `where`
 * is the field or a CSS selector for it.
 */
export async function type(where, value) {
  const field =
    typeof where === "string" ? await until(() => document.querySelector(where), `no ${where}`) : where;
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
  await new Promise((done) => setTimeout(done, 30));
}

export async function runTests() {
  const results = [];
  for (const { name, run } of tests) {
    try {
      await run();
      results.push({ name, ok: true });
    } catch (error) {
      results.push({ name, ok: false, error: String(error?.message ?? error) });
    }
  }
  return results;
}
