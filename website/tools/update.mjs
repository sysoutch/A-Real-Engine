// Copies text that lives elsewhere in the repository into the website: the
// guides from docs/, and the scripts shown on the first page.
//   node website/tools/update.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = dirname(dirname(fileURLToPath(import.meta.url)));
const repository = dirname(site);
const read = (...path) => readFileSync(join(...path), "utf8").replaceAll("\r\n", "\n");

const pages = [
  ["projects", "Starting a project"],
  ["scripting", "Scripting in Lua"],
  ["csharp", "Scripting in C#"],
  ["script-api", "Script functions"],
  ["models", "3D models"],
  ["animation", "Animation"],
  ["landscape", "Landscapes"],
  ["interface", "User interfaces"],
];

const escape = (text) =>
  text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const words = {
  lua: "and break do else elseif end false for function if in local nil not or repeat return then true until while",
  cs: "base bool class double else false float for foreach if in int is new null override public return static string this true var void while yield",
  rust: "as else enum false fn for if impl in let match mut pub return self struct true use while",
};

function highlight(code, language) {
  if (!words[language]) return escape(code);
  const known = new Set(words[language].split(" "));
  const note = language === "lua" ? "--[^\\n]*" : "//[^\\n]*";
  const parts = new RegExp(`(${note})|("(?:\\\\.|[^"\\\\\\n])*")|([A-Za-z_]\\w*)|[\\s\\S]`, "g");
  return code.replace(parts, (all, comment, string, word) => {
    const kind = comment ? "c" : string ? "s" : word && known.has(word) ? "k" : "";
    return kind ? `<span class="${kind}">${escape(all)}</span>` : escape(all);
  });
}

const block = (code, language) =>
  `<pre tabindex="0"><code>${highlight(code.trimEnd(), language)}</code></pre>`;

function inline(text) {
  return text
    .split(/(`[^`]+`)/)
    .map((part) => {
      if (/^`.+`$/.test(part)) return `<code>${escape(part.slice(1, -1))}</code>`;
      return escape(part).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>");
    })
    .join("")
    .replace(/\[([^\]]+)\]\(([\w-]+)\.md\)/g, (_, name, id) => {
      if (!pages.some(([known]) => known === id)) throw new Error(`add docs/${id}.md to the list of pages`);
      return `<a href="${id}.html">${name}</a>`;
    })
    .replace(/&lt;(https?:[^\s&]+)&gt;/g, '<a href="$1">$1</a>')
    .replace(/\[([^\]]+)\]\((https?:[^)]+)\)/g, '<a href="$2">$1</a>');
}

const slug = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

// Only the parts of Markdown that docs/ uses.
function convert(markdown) {
  const lines = markdown.split("\n");
  const out = [];
  let at = 0;
  const cells = (line) =>
    line.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((cell) => inline(cell.trim()));
  while (at < lines.length) {
    const line = lines[at];
    const heading = /^(#{1,3}) (.+)/.exec(line);
    if (!line.trim()) {
      at++;
    } else if (heading) {
      const level = heading[1].length;
      out.push(`<h${level} id="${slug(heading[2])}">${inline(heading[2])}</h${level}>`);
      at++;
    } else if (line.startsWith("```")) {
      const end = lines.indexOf("```", at + 1);
      out.push(block(lines.slice(at + 1, end).join("\n"), line.slice(3).replace("csharp", "cs")));
      at = end + 1;
    } else if (line.startsWith("|")) {
      const head = cells(line);
      at += 2;
      const rows = [];
      while (lines[at]?.startsWith("|")) rows.push(cells(lines[at++]));
      out.push(
        `<div class="table" tabindex="0" role="region" aria-label="Table"><table><thead><tr>${head.map((c) => `<th scope="col">${c}</th>`).join("")}</tr></thead><tbody>` +
          rows.map((row) => `<tr>${row.map((c) => `<td>${c}</td>`).join("")}</tr>`).join("") +
          "</tbody></table></div>",
      );
    } else if (/^(- |\d+\. )/.test(line)) {
      const tag = line.startsWith("- ") ? "ul" : "ol";
      const items = [];
      while (lines[at]?.trim() && (/^(- |\d+\. )/.test(lines[at]) || /^\s/.test(lines[at]))) {
        const item = /^(?:- |\d+\. )(.*)/.exec(lines[at]);
        if (item) items.push(item[1]);
        else items[items.length - 1] += ` ${lines[at].trim()}`;
        at++;
      }
      out.push(`<${tag}>${items.map((item) => `<li>${inline(item)}</li>`).join("")}</${tag}>`);
    } else {
      const text = [];
      while (lines[at]?.trim() && !/^(#|```|\||- |\d+\. )/.test(lines[at])) text.push(lines[at++].trim());
      out.push(`<p>${inline(text.join(" "))}</p>`);
    }
  }
  return out.join("\n");
}

const page = (id, title, body) => `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} – A Real Engine</title>
<link rel="icon" href="../img/icon.png">
<link rel="stylesheet" href="../css/site.css">
</head>
<body class="docs-page">
<!-- Made by tools/update.mjs. Change the file in docs/ instead. -->
<a class="skip" href="#main">Skip to the content</a>
<header class="top">
  <a class="name" href="../">A Real Engine</a>
  <nav aria-label="Main">
    <a href="../#scripts">Scripts</a>
    <a href="../#editor">Editor</a>
    <a href="../#platforms">Platforms</a>
    <a href="../#start">Get started</a>
    <a href="./">Docs</a>
  </nav>
</header>
<div class="wide docs">
<aside aria-label="Guides">
${pages.map(([other, name]) => `  <a href="${other}.html"${other === id ? ' aria-current="page"' : ""}>${name}</a>`).join("\n")}
</aside>
<main id="main"><article>
${body}
</article></main>
</div>
</body>
</html>
`;

writeFileSync(join(site, "license.txt"), read(repository, "LICENSE"));

for (const [id, title] of pages) {
  writeFileSync(join(site, "docs", `${id}.html`), page(id, title, convert(read(repository, "docs", `${id}.md`))));
}

const guide = (id, title, text) => `<h2><a href="${id}.html">${title}</a></h2>\n<p>${text}</p>`;
writeFileSync(
  join(site, "docs", "index.html"),
  page("", "Docs", [
    "<h1>Docs</h1>",
    guide("projects", "Starting a project", "The hub, and the presets for game types, cameras and platforms. Start here."),
    guide("scripting", "Scripting in Lua", "How to write a first script, wait, react to touches and find mistakes."),
    guide("csharp", "Scripting in C#", "What is different in C#, what you need for it, and the names of the functions."),
    guide("script-api", "Script functions", "Every function and property that scripts can use, in one list."),
    guide("models", "3D models", "How to bring in glTF models, make them solid and use them in scripts."),
    guide("animation", "Animation", "How characters and sprites move, and how rules switch between animations."),
    guide("interface", "User interfaces", "How to make menus, scores, health bars and sliders."),
  ].join("\n")),
);

const first = join(site, "index.html");
writeFileSync(
  first,
  read(first).replace(/(<!-- code (\S+) -->)[\s\S]*?(<!-- end code -->)/g, (_, start, path, end) =>
    `${start}\n${block(read(repository, path), extname(path).slice(1))}\n${end}`),
);
