// Packs players for exported games as files of their own for a release, which the
// editor downloads when somebody exports with them (crates/real_editor/src/export/players.rs):
//   node installer/pack_players.mjs <folder> <name>=<folder or file> ...
// It writes a-real-engine-<version>-player-<name>.tar.gz for each, and adds their sizes
// and checksums to players.json in the same folder, which goes next to the editor.

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const names = ["web", "windows", "windows-fast", "linux", "linux-fast"];
const block = 512;
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const [folder, ...wanted] = process.argv.slice(2);
const players = wanted.map((one) => [one.slice(0, one.indexOf("=")), one.slice(one.indexOf("=") + 1)]);
if (!folder || !players.length || players.some(([name, from]) => !names.includes(name) || !existsSync(from))) {
  console.error(`usage: node installer/pack_players.mjs <folder> <name>=<folder or file> ...\nnames: ${names.join(", ")}`);
  process.exit(2);
}

const version = readFileSync(join(root, "Cargo.toml"), "utf8").match(/^version = "(.+)"/m)[1];

/** All files below a folder in a fixed order, with their names inside of it. */
function filesIn(from, inside = "") {
  if (statSync(from).isFile()) return [[basename(from), from]];
  const entries = readdirSync(from, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1));
  return entries.flatMap((entry) => {
    const name = inside + entry.name;
    const path = join(from, entry.name);
    return entry.isDirectory() ? filesIn(path, `${name}/`) : [[name, path]];
  });
}

/** The header of a file in a tar, without the name of whoever packs it and without a date. */
function header(name, size) {
  if (Buffer.byteLength(name) > 100) throw new Error(`${name} is too long for a tar`);
  const bytes = Buffer.alloc(block);
  const octal = (number, at, digits) => bytes.write(number.toString(8).padStart(digits, "0"), at);
  const isProgram = name.startsWith("real_player");
  bytes.write(name, 0);
  octal(isProgram ? 0o755 : 0o644, 100, 7);
  octal(0, 108, 7);
  octal(0, 116, 7);
  octal(size, 124, 11);
  octal(0, 136, 11);
  bytes.fill(" ", 148, 156);
  bytes.write("0", 156);
  bytes.write("ustar\x0000", 257, "latin1");
  octal(bytes.reduce((sum, byte) => sum + byte, 0), 148, 6);
  bytes[154] = 0;
  return bytes;
}

mkdirSync(folder, { recursive: true });
const list = join(folder, "players.json");
let listed = existsSync(list) ? JSON.parse(readFileSync(list, "utf8")) : [];
for (const [name, from] of players) {
  const parts = filesIn(from).flatMap(([inside, path]) => {
    const content = readFileSync(path);
    return [header(inside, content.length), content, Buffer.alloc((block - (content.length % block)) % block)];
  });
  const packed = gzipSync(Buffer.concat([...parts, Buffer.alloc(2 * block)]), { level: 9 });
  const file = `a-real-engine-${version}-player-${name}.tar.gz`;
  writeFileSync(join(folder, file), packed);
  listed = listed.filter((one) => one.path !== name);
  listed.push({ path: name, bytes: packed.length, sha256: createHash("sha256").update(packed).digest("hex") });
  console.log(`${file}: ${(packed.length / 1e6).toFixed(1)} MB`);
}
writeFileSync(list, `${JSON.stringify(listed, null, 2)}\n`);
