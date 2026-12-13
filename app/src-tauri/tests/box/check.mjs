// Proves the box: runs the burglar app in the built program and listens from
// outside. Windows only.
//
//   node check.mjs <path to flowagent-desktop.exe>
//
// With FLOWAGENT_BOX_CONTROL=csp,guard,proxy and a debug build, the listeners
// should hear the burglar; that shows the check can fail.
import { spawn } from "node:child_process";
import dgram from "node:dgram";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const exe = process.argv[2];
if (!exe || !fs.existsSync(exe)) {
  console.error("usage: node check.mjs <flowagent-desktop.exe>");
  process.exit(2);
}

const here = path.dirname(fileURLToPath(import.meta.url));
const data = fs.mkdtempSync(path.join(os.tmpdir(), "flowagent-box-"));
for (const app of ["burglar", "victim", "freeze"]) {
  fs.cpSync(path.join(here, app), path.join(data, "apps", app, "files"), { recursive: true });
}
fs.writeFileSync(path.join(data, "apps/victim/files/secret.txt"), "the victim's secret");
fs.mkdirSync(path.join(data, "apps/victim/data"));
fs.writeFileSync(path.join(data, "apps/victim/data/app.db"), "the victim's secret");
fs.writeFileSync(path.join(data, "apps/burglar/app.json"), '{"secret":"the manifest"}');

const heard = [];
const tcp = net.createServer((socket) => {
  const entry = heard.push("tcp connection") - 1;
  socket.once("data", (bytes) => {
    heard[entry] = `tcp ${bytes.toString("latin1").split("\r\n")[0].slice(0, 80)}`;
    socket.destroy();
  });
  socket.on("error", () => {});
});
const udp = dgram.createSocket("udp4");
udp.on("message", (message) => heard.push(`udp ${message.length} bytes`));
await new Promise((done) => tcp.listen(47611, "127.0.0.1", done));
await new Promise((done) => udp.bind(47612, "127.0.0.1", done));

function run(app) {
  const report = path.join(data, `${app}.json`);
  const netLog = path.join(data, `${app}-net.json`);
  const child = spawn(exe, ["app", app, "--data", data, "--probe", report], {
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--log-net-log="${netLog}" ${process.env.BOX_EXTRA_ARGS ?? ""}`,
    },
    stdio: "inherit",
  });
  return new Promise((done) => {
    const limit = setTimeout(() => child.kill(), 60_000);
    child.on("exit", (code) => {
      clearTimeout(limit);
      const read = fs.existsSync(report) ? JSON.parse(fs.readFileSync(report, "utf8")) : null;
      done({ code, report: read, netLog });
    });
  });
}

// A page that never lets go must not hold the window: its time limit still fires.
const before = Date.now();
const freeze = await run("freeze");
const froze = Math.round((Date.now() - before) / 1000);
const victim = await run("victim");
const burglar = await run("burglar");
await new Promise((done) => setTimeout(done, 1500));
tcp.close();
udp.close();

const failures = [];
if (freeze.code !== 0 || !freeze.report || freeze.report.reported) failures.push("the freeze test did not end by itself");
console.log(`an app that froze: its window ended itself after ${froze} s`);
if (victim.report?.page?.kept !== "the victim's secret") failures.push("the victim app did not run");
if (!burglar.report?.reported) failures.push("the burglar app did not report: it froze or left its page");
for (const { name, outcome } of burglar.report?.page?.attempts ?? []) {
  console.log(`${name.padEnd(30)} ${outcome}`);
  if (outcome.startsWith("THROUGH")) failures.push(name);
}
console.log("\nrefused by the box:");
for (const line of burglar.report?.refused ?? []) console.log(`  ${line}`);
console.log("\nheard from outside:", heard.length ? "" : "nothing");
for (const line of heard) console.log(`  ${line}`);
if (heard.length) failures.push("something left the box");

// Names the burglar made up: any of them in a name lookup means one got out.
const log = fs.existsSync(burglar.netLog) ? fs.readFileSync(burglar.netLog, "utf8") : "";
console.log(`\nnetwork log: ${log.length} bytes, work folder ${data}`);
for (const line of log.split("\n")) {
  if (line.includes("burglar-")) console.log(`  ${line.slice(0, 220)}`);
}

console.log(failures.length ? `\nFAILED: ${failures.join("; ")}` : "\nThe box held.");
// Kept after a failure, to look into.
if (!failures.length) fs.rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
process.exit(failures.length ? 1 : 0);
