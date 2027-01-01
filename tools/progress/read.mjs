// Reads what Cargo, its tests and the checks of games print, line by line, and keeps
// what the page shows: what is going on now, how much is done, and what went wrong.

const MOST_PROBLEMS = 20;
const LINES_OF_A_PROBLEM = 14;

/// What is known about a step before it has said anything.
export const nothingYet = () => ({ now: "", done: 0, total: 0, unit: "", parts: [], problems: [], lines: [] });

// The newest lines, for the end of the page.
const LINES = 60;

/// Gives a function that takes one line at a time and changes `seen`.
export function reader(kind, seen) {
  const read = { cargo, tests, game }[kind]?.(seen) ?? (() => {});
  return (line) => {
    line = line.trimEnd();
    if (line) {
      seen.lines.push(line);
      if (seen.lines.length > LINES) seen.lines.shift();
    }
    read(line);
  };
}

// Errors and warnings of the compiler end with an empty line.
function complaints(seen) {
  let open = null;
  return (line) => {
    // The last line of Cargo only counts what was said before.
    const starts = /^(error|warning)(\[\w+\])?: (?!.* generated \d+ warning)/.test(line);
    if (starts && seen.problems.length < MOST_PROBLEMS) {
      open = { title: line, text: [], mild: line.startsWith("warning") };
      seen.problems.push(open);
    } else if (!line) open = null;
    else if (open && open.text.length < LINES_OF_A_PROBLEM) open.text.push(line);
  };
}

function cargo(seen) {
  const complain = complaints(seen);
  seen.unit = "crates";
  return (line) => {
    const crate = /^\s*(Compiling|Checking) (\S+)/.exec(line);
    if (crate) {
      seen.done++;
      seen.now = crate[2];
    } else complain(line);
  };
}

// `part.total` comes from a list of all tests, see `countTests`.
function tests(seen) {
  const complain = complaints(seen);
  let part = null;
  let failure = null;
  seen.unit = "tests";
  return (line) => {
    const program = programOf(line);
    if (program) {
      part = seen.parts.find((part) => part.name === program && part.state === "waiting");
      if (!part) seen.parts.push((part = { name: program, done: 0, total: 0, failed: 0 }));
      part.state = "running";
      seen.now = program;
      return;
    }
    const test = /^test (.+?)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/.exec(line);
    if (test && part) {
      // Some tests start a test program of their own, whose lines come here too.
      if (!part.total || part.done < part.total) {
        part.done++;
        seen.done++;
      }
      if (test[2] === "FAILED") part.failed++;
      seen.now = `${part.name}: ${test[1]}`;
      return;
    }
    const slow = /^test (.+) has been running for over/.exec(line);
    if (slow && part) seen.now = `${part.name}: ${slow[1]} (takes longer than a minute)`;
    const result = /^test result: (\w+)/.exec(line);
    if (result && part) {
      // Output of a test can tear a line apart, so the count may be short.
      seen.done += part.total - Math.min(part.done, part.total);
      part.done = Math.max(part.done, part.total);
      part.state = result[1] === "ok" ? "good" : "bad";
      failure = null;
      return;
    }
    const failed = /^---- (.+) stdout ----/.exec(line);
    if (failed) {
      failure = { title: `${part?.name ?? ""}: ${failed[1]}`, text: [] };
      if (seen.problems.length < MOST_PROBLEMS) seen.problems.push(failure);
    } else if (failure) {
      if (line === "failures:") failure = null;
      else if (line && failure.text.length < LINES_OF_A_PROBLEM) failure.text.push(line);
    } else complain(line);
  };
}

/// "real_engine" from the line that Cargo prints before the tests of a program.
function programOf(line) {
  const program = /^\s*Running (?:unittests )?(.+?) \((.+?)\)/.exec(line);
  if (!program) return null;
  const file = program[2].split(/[\\/]/).pop();
  return file.replace(/\.exe$/, "").replace(/-[0-9a-f]{16}$/, "");
}

/// The parts of a test run, from what `-- --list` prints.
export function countTests(text) {
  const parts = [];
  for (const line of text.split(/\r?\n/)) {
    const name = programOf(line);
    if (name) parts.push({ name, done: 0, total: 0, failed: 0, state: "waiting" });
    const count = /^(\d+) tests?, \d+ benchmarks?/.exec(line);
    if (count && parts.length) parts.at(-1).total = Number(count[1]);
  }
  return parts.filter((part) => part.total > 0);
}

// What web/check.mjs prints: "good hybrid-webgl: 120 a second", and below "BAD" what is wrong.
function game(seen) {
  seen.unit = "runs";
  seen.total = 2;
  seen.now = "WebGPU";
  return (line) => {
    const result = /^(good|BAD )\s*([^:]+)(?:: (.*))?/.exec(line);
    if (result) {
      const good = result[1] === "good";
      const way = result[2].endsWith("-webgl") ? "WebGL" : "WebGPU";
      seen.parts.push({ name: way, state: good ? "good" : "bad", said: result[3] ?? "", picture: result[2].trim() });
      seen.done++;
      seen.now = seen.done < seen.total ? "WebGL" : "";
      if (!good) seen.problems.push({ title: `${way} went wrong`, text: [] });
    } else if (line.startsWith("waiting for")) seen.now = "waits until another game is closed";
    else if (/^ {5}/.test(line)) seen.problems.at(-1)?.text.push(line.trim());
  };
}
