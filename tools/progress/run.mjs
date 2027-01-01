// Runs checks one after the other and shows on a page how far they are.
//   node tools/progress/run.mjs full
//   node tools/progress/run.mjs games coin_rush hybrid
// The page is target/progress/index.html. It needs no server: open it once and leave it open.
import { spawn, spawnSync } from "node:child_process";
import { closeSync, copyFileSync, mkdirSync, openSync, readFileSync, readSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { plans } from "./plans.mjs";
import { countTests, nothingYet, reader } from "./read.mjs";

const EVERY_MS = 500;
const RUNS_KEPT = 30;
const here = dirname(fileURLToPath(import.meta.url));
const root = dirname(dirname(here));
const folder = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "progress");
const pictures = join(folder, "pictures");
const historyFile = join(folder, "history.json");

const [wanted, ...words] = process.argv.slice(2);
const plan = plans[wanted]?.make(words, { root, pictures });
if (!plan?.steps.length || plan.steps.some((step) => !step.command.length)) {
  console.log(`node tools/progress/run.mjs\n${Object.values(plans).map((plan) => `  ${plan.help}`).join("\n")}`);
  process.exit(2);
}

const readJson = (file, otherwise) => {
  try { return JSON.parse(readFileSync(file, "utf8")); } catch { return otherwise; }
};
// A page that reads in the middle of writing would see half of it.
const writeWhole = (file, text) => {
  writeFileSync(`${file}.new`, text);
  for (let tries = 0; ; tries++) {
    try { return renameSync(`${file}.new`, file); } catch (error) {
      // Windows refuses while somebody reads the old one.
      if (tries === 20) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
    }
  }
};
const isAlive = (pid) => {
  try { return process.kill(pid, 0); } catch { return false; }
};

mkdirSync(pictures, { recursive: true });
const before = readJson(join(folder, "state.json"), null);
if (before?.state === "running" && isAlive(before.pid)) {
  console.log(`"${before.title}" is still running (process ${before.pid}).`);
  process.exit(2);
}
copyFileSync(join(here, "page.html"), join(folder, "index.html"));

const history = readJson(historyFile, []);
/// How long a step took when it last went well.
const lastTime = (name) => history.find((run) => run.title === plan.title && run.steps[name])?.steps[name] ?? null;
const state = {
  title: plan.title, pid: process.pid, state: "running", started: Date.now(), ended: null, beat: 0,
  steps: plan.steps.map(({ name, about, kind }) => ({
    name, about, kind, state: "waiting", started: null, ended: null, expected: lastTime(name), ...nothingYet(),
  })),
  earlier: history.slice(0, 12).map(({ steps, ...run }) => run),
};
const save = () => {
  state.beat = Date.now();
  const text = JSON.stringify(state);
  writeWhole(join(folder, "state.json"), text);
  // A page that was opened from the disk may load scripts, but no other files.
  writeWhole(join(folder, "state.js"), `showProgress(${text.replaceAll("<", "\\u003c")});`);
};

let child = null;
let server = null;
const end = (program) => {
  if (!program || program.exitCode !== null) return;
  // Cargo and Chrome have programs of their own below them.
  if (process.platform === "win32") spawnSync("taskkill", ["/PID", String(program.pid), "/T", "/F"], { stdio: "ignore" });
  else program.kill();
};

async function runStep({ command, kind, minutes }, step, number) {
  step.state = "running";
  step.started = Date.now();
  save();
  if (kind === "tests") {
    step.now = "counts the tests";
    save();
    const list = spawnSync(command[0], [...command.slice(1).filter((word) => word !== "--no-fail-fast"), "--", "--list"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, shell: false });
    // Which program is next is said on the other channel, in the same order as the lists.
    step.parts = partsOf(list);
    step.total = step.parts.reduce((sum, part) => sum + part.total, 0);
  }
  // Both channels go into one file, so that their lines stay in order.
  const file = join(folder, `step-${number + 1}.log`);
  rmSync(file, { force: true });
  const into = openSync(file, "a");
  child = spawn(command[0], command.slice(1), { cwd: root, stdio: ["ignore", into, into] });
  let failed = null;
  const over = new Promise((done) => {
    child.once("error", (error) => done((failed = error.message)));
    child.once("exit", done);
  });
  const from = openSync(file, "r");
  const read = reader(kind, step);
  const block = Buffer.alloc(1 << 16);
  let rest = Buffer.alloc(0);
  const catchUp = () => {
    for (let length; (length = readSync(from, block, 0, block.length, null)) > 0; ) {
      const all = Buffer.concat([rest, block.subarray(0, length)]);
      const until = all.lastIndexOf(10) + 1;
      rest = Buffer.from(all.subarray(until));
      if (until) all.subarray(0, until - 1).toString("utf8").split("\n").forEach(read);
    }
    save();
  };
  const timer = setInterval(() => {
    catchUp();
    if (minutes && !failed && Date.now() - step.started > minutes * 60_000) {
      failed = `It took longer than ${minutes} minutes and was stopped.`;
      end(child);
    }
  }, EVERY_MS);
  const code = await over;
  clearInterval(timer);
  catchUp();
  if (rest.length) read(rest.toString("utf8"));
  closeSync(from);
  closeSync(into);
  if (failed) step.problems.unshift({ title: failed, text: [] });
  step.state = code === 0 && !failed ? "good" : "bad";
  if (step.state === "bad" && !step.problems.length) step.problems.push({ title: `It ended with code ${code}.`, text: step.lines.slice(-8) });
  step.now = "";
  step.ended = Date.now();
  child = null;
  save();
  console.log(`${step.state === "good" ? "good" : "BAD "} ${step.name}: ${((step.ended - step.started) / 1000).toFixed(0)} s${step.total ? `, ${step.done} of ${step.total} ${step.unit}` : ""}`);
  for (const problem of step.problems.slice(0, 5)) console.log(`     ${problem.title}\n${problem.text.map((line) => `       ${line}`).join("\n")}`);
}

/// Cargo names the programs on one channel, and they list their tests on the other.
function partsOf({ stdout, stderr }) {
  const names = (stderr ?? "").split("\n").filter((line) => /^\s*Running /.test(line));
  const counts = (stdout ?? "").split("\n").filter((line) => /^\d+ tests?, /.test(line));
  return countTests(names.flatMap((name, index) => [name, counts[index] ?? ""]).join("\n"));
}

const finish = (how) => {
  state.state = how;
  state.ended = Date.now();
  const steps = Object.fromEntries(state.steps.filter((step) => step.state === "good").map((step) => [step.name, step.ended - step.started]));
  const { title, started, ended } = state;
  const run = { title, started, ended, state: how };
  writeWhole(historyFile, JSON.stringify([{ ...run, steps }, ...history].slice(0, RUNS_KEPT)));
  save();
  end(server);
};
for (const signal of ["SIGINT", "SIGTERM", "SIGBREAK"]) {
  process.on(signal, () => {
    end(child);
    for (const step of state.steps) if (step.state === "running") Object.assign(step, { state: "stopped", ended: Date.now(), now: "" });
    finish("stopped");
    process.exit(1);
  });
}

console.log(`The page: ${join(folder, "index.html")}`);
if (plan.server) server = spawn(plan.server[0], plan.server.slice(1), { cwd: root, stdio: "ignore" });
for (const [number, step] of plan.steps.entries()) await runStep(step, state.steps[number], number);
const isGood = state.steps.every((step) => step.state === "good");
finish(isGood ? "good" : "bad");
console.log(isGood ? "ALL GOOD" : "SOMETHING WENT WRONG");
process.exit(isGood ? 0 : 1);
