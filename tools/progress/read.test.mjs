// node --test tools/progress/read.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { countTests, nothingYet, reader } from "./read.mjs";

const readAll = (kind, text, before = {}) => {
  const seen = { ...nothingYet(), ...before };
  text.split("\n").forEach(reader(kind, seen));
  return seen;
};
const program = "     Running unittests src\\lib.rs (C:\\target\\debug\\deps\\real_engine-0123456789abcdef.exe)";

test("tests are counted, and failures keep what they said", () => {
  const parts = countTests(`${program}\na: test\n3 tests, 0 benchmarks\n`);
  assert.deepEqual(parts.map(({ name, total }) => [name, total]), [["real_engine", 3]]);
  const seen = readAll("tests", `${program}\ntest a ... ok\ntest b ... FAILED\ntest c ... ignored, slow\n\nfailures:\n\n---- b stdout ----\nthread 'b' panicked at x.rs:1:\nno\n\nfailures:\n    b\n\ntest result: FAILED. 1 passed; 1 failed`, { parts, total: 3 });
  assert.equal(seen.done, 3);
  assert.deepEqual([seen.parts[0].state, seen.parts[0].failed], ["bad", 1]);
  assert.deepEqual(seen.problems, [{ title: "real_engine: b", text: ["thread 'b' panicked at x.rs:1:", "no"] }]);
});

test("tests inside of a test are not counted", () => {
  const parts = countTests(`${program}\n1 test, 0 benchmarks`);
  const seen = readAll("tests", `${program}\ntest inner ... ok\ntest a ... ok\ntest result: ok. 1 passed`, { parts, total: 1 });
  assert.deepEqual([seen.done, seen.parts[0].done, seen.parts[0].state], [1, 1, "good"]);
});

test("the compiler's complaints are kept, not its sums", () => {
  const seen = readAll("cargo", "   Compiling real_engine v0.7.0 (x)\nwarning: unused variable\n --> a.rs:1\n\nwarning: `real_engine` (lib) generated 1 warning\nerror[E0425]: cannot find b\n --> b.rs:2\n");
  assert.deepEqual([seen.done, seen.now], [1, "real_engine"]);
  assert.deepEqual(seen.problems.map(({ title, mild }) => [title, mild]), [["warning: unused variable", true], ["error[E0425]: cannot find b", false]]);
});

test("a game is played in two ways", () => {
  const seen = readAll("game", "good race-: 120 a second\nBAD  race-webgl: 60 a second\n     the picture is black (0, 0)");
  assert.deepEqual(seen.parts.map(({ name, state }) => [name, state]), [["WebGPU", "good"], ["WebGL", "bad"]]);
  assert.deepEqual(seen.problems[0].text, ["the picture is black (0, 0)"]);
});
