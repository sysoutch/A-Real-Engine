// Writes the preset scripts in JavaScript from those in TypeScript, by taking
// out the types. Run it after every change in ../typescript:
//   node crates/real_editor/templates/scripts/tools/javascript.mjs
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";

const from = new URL("../typescript/", import.meta.url);
const to = new URL("../javascript/", import.meta.url);

/** Types leave spaces behind, which nobody would write. Texts have no double spaces. */
function tidy(text) {
	const lines = text.split("\n").map((line) => {
		const [, start, rest] = /^(\t*) *(.*)$/.exec(line);
		const tight = rest.replace(/ {2,}/g, " ").replace(/ +([;,)])/g, "$1");
		return (start + tight.replace(/\) \./g, ").")).trimEnd();
	});
	const joined = lines.join("\n").replace(/^\t*;\n/gm, "");
	return joined.replace(/\n{3,}/g, "\n\n").trimStart();
}

mkdirSync(to, { recursive: true });
for (const name of readdirSync(from).filter((name) => name.endsWith(".ts"))) {
	const source = readFileSync(new URL(name, from), "utf8").replaceAll("\r\n", "\n");
	const plain = tidy(stripTypeScriptTypes(source)).replace(/(\w)\.ts\b/g, "$1.js");
	writeFileSync(new URL(name.replace(/\.ts$/, ".js"), to), plain);
}
