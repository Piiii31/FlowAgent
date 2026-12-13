// Run by FlowAgent on a throwaway database after the app is built or changed.
import { db, expect, test, type, until } from "/kit/flow.js";

const button = (words) =>
  [...document.querySelectorAll("button")].find((b) => b.textContent.trim().startsWith(words));

const rows = () => [...document.querySelectorAll("tbody tr")];

test("a customer can be added and is listed", async () => {
  (await until(() => button("Add customer"), "no Add button")).click();
  await until(() => document.querySelector("dialog[open]"), "the form did not open");
  await type('dialog [name="name"]', "Ana Example");
  await type('dialog [name="company"]', "Example Ltd");
  button("Save").click();
  await until(() => rows().some((row) => row.textContent.includes("Ana Example")), "not listed");
  const [saved] = await db.query("SELECT * FROM customers");
  expect(saved.company === "Example Ltd" && saved.stage === "lead", "not stored as typed");
});

test("search narrows the list", async () => {
  await type('input[type="search"]', "nobody at all");
  await until(() => rows().length === 0, "the list did not narrow");
  await type('input[type="search"]', "");
  await until(() => rows().length === 1, "the list did not come back");
});

test("Save stays in view when there is little room", async () => {
  button("Add customer").click();
  const dialog = await until(() => document.querySelector("dialog[open]"), "the form did not open");
  dialog.style.maxHeight = "320px";
  const box = dialog.getBoundingClientRect();
  const save = button("Save").getBoundingClientRect();
  button("Cancel").click();
  await until(() => !document.querySelector("dialog"), "the form did not close");
  expect(save.top >= box.top && save.bottom <= box.bottom, "Save is hidden below the form");
});

test("an empty name is refused", async () => {
  button("Add customer").click();
  await until(() => document.querySelector("dialog[open]"), "the form did not open");
  button("Save").click();
  await until(() => document.querySelector('dialog [role="alert"]'), "no message about the name");
  button("Cancel").click();
  await until(() => !document.querySelector("dialog"), "the form did not close");
  expect((await db.query("SELECT count(*) AS n FROM customers"))[0].n === 1, "a customer without a name was stored");
});
