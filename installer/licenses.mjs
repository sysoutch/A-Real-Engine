// Collects the license texts of every library that is part of the engine's
// programs into one file, which goes into the installer:
//   node installer/licenses.mjs <file to write> [the computers of the programs]
// It stops if a library has a license that nobody looked at yet.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const output = process.argv[2];
if (!output) {
  console.error("usage: node installer/licenses.mjs <file to write>");
  process.exit(2);
}

// The programs of the installer, and the computers they are built for.
const programs = ["real_editor", "real_runtime", "real_mcp"];
const systems = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];
const first = process.argv[3] ?? systems[0];
// Each editor also exports games for the other system and for browsers.
const platforms = [first, "wasm32-unknown-unknown", ...systems.filter((system) => system !== first)];

// Licenses that allow giving the programs away, with what they ask for: the
// text in this file. MPL-2.0 also asks that the source of those libraries
// stays available, which it is, unchanged, on crates.io.
const allowed = new Set([
  "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "Zlib", "ISC", "0BSD", "BSD-2-Clause",
  "BSD-3-Clause", "BSL-1.0", "Unlicense", "CC0-1.0", "Unicode-3.0", "Unicode-DFS-2016", "MPL-2.0",
  "OFL-1.1", "Ubuntu-font-1.0",
]);

// "(MIT OR Apache-2.0) AND Unicode-3.0" is fine if, in every part joined by
// AND, at least one choice is allowed. Old crates write "/" for OR.
function fits(expression) {
  const parts = expression.replaceAll("/", " OR ").split(/\s+AND\s+/);
  return parts.every((part) =>
    part.replace(/[()]/g, "").split(/\s+OR\s+/).some((choice) => allowed.has(choice.trim())));
}

// Everything the programs are made of. What is only needed to build or to
// test them is not in the program files.
const packages = new Map();
const used = new Set();
for (const platform of platforms) {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--filter-platform", platform, "--features", "real_runtime/v8"], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 1 << 28,
    }),
  );
  for (const one of metadata.packages) packages.set(one.id, one);
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  // Only the player runs in browsers.
  const roots = platform === platforms[0] ? programs : ["real_runtime"];
  const open = metadata.packages.filter((one) => roots.includes(one.name)).map((one) => one.id);
  const seen = new Set();
  while (open.length) {
    const id = open.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    used.add(id);
    for (const dependency of nodes.get(id).deps) {
      if (dependency.dep_kinds.some((kind) => kind.kind === null)) open.push(dependency.pkg);
    }
  }
}

// V8 is in the player for fast JavaScript, as a finished library. The crate that
// brings it leaves out the licenses of V8 and of what V8 is made of. They were
// taken from the credits of a Chromium, which contains the same parts. Look at
// `third_party` in the crate for new ones before changing its version here.
const V8 = "158.1.0";

const isText = /^(licen[sc]e|copying|unlicense|notice|copyright|authors)/i;
const libraries = [...used]
  .map((id) => packages.get(id))
  // Not the engine's own crates, but changed copies of others.
  .filter((one) => one.source !== null || dirname(dirname(one.manifest_path)) === join(root, "vendor"))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

// Code by others inside of a library, with its texts in places of their own.
// Of a source file, only the comment with the license is taken.
const inside = {
  "aws-lc-sys": ["aws-lc/LICENSE"],
  "rquickjs-sys": ["quickjs/LICENSE", "quickjs/libunicode-table.h"],
};
const comment = (source) => /\/\*((?:(?!\*\/)[^])*LICENSE[^]*?)\*\//.exec(source)?.[1];

const problems = [];
const texts = new Map(); // text -> the libraries it belongs to
const without = [];
for (const library of libraries) {
  const label = `${library.name} ${library.version}`;
  if (!library.license) {
    if (!library.license_file) problems.push(`${label} names no license`);
  } else if (!fits(library.license)) {
    problems.push(`${label} has the license "${library.license}", which is not on the list in installer/licenses.mjs`);
  }
  const folder = dirname(library.manifest_path);
  const entries = readdirSync(folder, { withFileTypes: true });
  const files = entries.filter((one) => one.isFile() && isText.test(one.name)).map((one) => one.name).sort();
  // Fonts and other things inside a library come with texts next to them.
  for (const inner of entries) {
    if (!inner.isDirectory() || !/^(fonts?|licen[sc]es?)$/i.test(inner.name)) continue;
    const texts = readdirSync(join(folder, inner.name)).filter((name) => /\.(txt|md)$/i.test(name) || isText.test(name));
    files.push(...texts.sort().map((name) => join(inner.name, name)));
  }
  if (library.license_file && !files.includes(library.license_file)) files.push(library.license_file);
  const parts = inside[library.name] ?? [];
  for (const file of parts) {
    if (!existsSync(join(folder, file))) problems.push(`${label} has no ${file} any more, which has the license of a part of it`);
  }
  let found = false;
  for (const file of [...files, ...parts]) {
    const path = join(folder, file);
    if (!existsSync(path)) continue;
    let text = readFileSync(path, "utf8").replaceAll("\r\n", "\n").trim();
    if (/\.[ch]$/.test(file)) text = comment(text)?.trim() ?? "";
    if (!text && parts.includes(file)) problems.push(`${label}: no license was found in ${file}`);
    if (!text) continue;
    found = true;
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(label);
  }
  if (!found) without.push(library);
}
if (libraries.some((one) => one.name === "v8" && one.version !== V8)) {
  problems.push("V8 has another version than the one whose parts are in installer/v8_licenses.json");
}
for (const part of JSON.parse(readFileSync(join(root, "installer/v8_licenses.json"), "utf8"))) {
  if (!texts.has(part.text)) texts.set(part.text, []);
  texts.get(part.text).push(...part.for.map((name) => (name === "V8" ? name : `${name} (in V8)`)));
}
if (problems.length) {
  console.error(`The licenses were not written:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}

const line = "=".repeat(78);
const wrap = (words, indent = "  ") => {
  const lines = [];
  let current = indent;
  for (const word of words) {
    if (current.length + word.length > 76 && current.trim()) {
      lines.push(current.trimEnd());
      current = indent;
    }
    current += `${word}, `;
  }
  lines.push(current.trimEnd().replace(/,$/, ""));
  return lines.join("\n");
};

const own = (path) => readFileSync(join(root, path), "utf8").replaceAll("\r\n", "\n").trim();

let text = `Licenses of what A Real Engine is made of
${line}

A Real Engine itself is under the MIT license, which is in license.txt.

Its programs contain ${libraries.length} libraries by other people, the icons of Phosphor
and the standard library of Rust. Their licenses ask that these texts come
along. Games made with the engine contain many of the same libraries.

Libraries under the Mozilla Public License 2.0 are used unchanged. Their
source is on https://crates.io under the name and version given here.

Contents:
  1. The libraries and their licenses
  2. Other parts
  3. The license texts


1. The libraries and their licenses
${line}

${libraries.map((one) => `  ${one.name} ${one.version}: ${one.license ?? "see its text below"}`).join("\n")}


2. Other parts
${line}

The standard library of Rust is part of every program. It is under the MIT
license or the Apache License 2.0, copyright of The Rust Project
contributors, https://www.rust-lang.org. Both texts are below.

The fonts of the editor, Ubuntu, Hack and Noto Emoji, come with the library
epaint_default_fonts. Their licenses are below, under its name.

The player for games with fast JavaScript contains V8, the JavaScript engine of
the Chromium project, https://v8.dev, and what that is made of, such as ICU. It is
under the BSD license. Its texts are below, marked with "in V8".

The icons in games and in the editor are from Phosphor,
https://phosphoricons.com:

${own("crates/real_ui/icons/LICENSE.txt")}

The font of the ready-made interface parts, Ubuntu Medium:

${own("crates/real_ui/fonts/LICENSE.txt")}
`;

if (without.length) {
  text += `
These libraries name their license and bring no text of their own. The texts
of these licenses are below, with other libraries:

${without
  .map((one) => {
    const by = one.authors?.length ? `, by ${one.authors.join(", ")}` : "";
    const where = one.repository ? `, ${one.repository}` : "";
    return `  ${one.name} ${one.version}: ${one.license}${by}${where}`;
  })
  .join("\n")}
`;
}

text += `

3. The license texts
${line}
`;
// Texts shared by many libraries first, which are the general ones.
const blocks = [...texts].sort((a, b) => b[1].length - a[1].length || a[1][0].localeCompare(b[1][0]));
for (const [body, labels] of blocks) {
  text += `\n${line}\nFor:\n${wrap(labels)}\n${line}\n\n${body}\n`;
}

mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, text.replaceAll("\n", "\r\n"));
console.log(
  `${output}: ${libraries.length} libraries, ${texts.size} texts, ${without.length} without a text of their own, ${(text.length / 1024).toFixed(0)} KB`,
);
