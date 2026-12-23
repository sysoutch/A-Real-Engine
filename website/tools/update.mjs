// Makes the parts of the website that come from elsewhere: the guides from
// docs/, the scripts shown on the first page, the foot of every page, and the
// styles from tools/scss.
//   node website/tools/update.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = dirname(dirname(fileURLToPath(import.meta.url)));
const repository = dirname(site);
const read = (...path) => readFileSync(join(...path), "utf8").replaceAll("\r\n", "\n");

const pages = [
  ["projects", "Starting a project"],
  ["assistant", "Working with an assistant"],
  ["assistant-tools", "The assistant's tools"],
  ["scripting", "Scripting in Lua"],
  ["csharp", "Scripting in C#"],
  ["script-api", "Script functions"],
  ["models", "3D models"],
  ["animation", "Animation"],
  ["landscape", "Landscapes"],
  ["worlds", "Worlds from text"],
  ["interface", "User interfaces"],
];

// One line about each guide, for the list of guides and for shared links.
const abouts = {
  projects: "The hub, and the presets for game types, cameras and platforms. Start here.",
  assistant: "Let an assistant such as Claude build and play your game in the open editor while you watch.",
  "assistant-tools": "Everything an assistant can do in the editor, tool by tool.",
  scripting: "How to write a first script, wait, react to touches and find mistakes.",
  csharp: "What is different in C#, what you need for it, and the names of the functions.",
  "script-api": "Every function and property that scripts can use, in one list.",
  models: "How to bring in glTF models, make them solid and use them in scripts.",
  animation: "How characters and sprites move, and how rules switch between animations.",
  landscape: "Water, snow, grass and ground, mirror images, looks, shadows and quality.",
  worlds: "Describe streams, roads, houses and woods in a text file and build the landscape with Via.",
  interface: "How to make menus, scores, health bars and sliders.",
};
const about = (id) => {
  if (!id) return "The guides of A Real Engine, a game engine for 2D and 3D games.";
  if (!abouts[id]) throw new Error(`add a line about docs/${id}.md to abouts`);
  return abouts[id];
};

const escape = (text) =>
  text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const unescape = (text) =>
  text.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&amp;", "&");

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

// The logo: a cut gem of nine flat faces, lit from the top left. All its
// colors come from one hue, `--gem-hue`, which the page can change. The file
// img/gem.svg and the page icons show it in gold.
const GEM_HUE = 44;
const gemFaces = [
  // points, saturation, lightness, how far the hue turns towards the shade
  ["6,26 20,10 22,26", 92, 68, 0],
  ["20,10 44,10 32,26", 95, 84, 0],
  ["20,10 32,26 22,26", 88, 56, 0],
  ["44,10 42,26 32,26", 88, 56, 0],
  ["44,10 58,26 42,26", 82, 45, 6],
  ["6,26 22,26 32,58", 88, 56, 0],
  ["22,26 32,26 32,58", 92, 68, 0],
  ["32,26 42,26 32,58", 82, 45, 6],
  ["42,26 58,26 32,58", 78, 34, 12],
];
const gem = (size, attributes = 'class="gem" aria-hidden="true"') => {
  const faces = gemFaces.map(([points, saturation, lightness, turn]) => {
    const color = `hsl(calc(var(--gem-hue, ${GEM_HUE}) - ${turn}) ${saturation}% ${lightness}%)`;
    // The thin line in the same color closes the hairlines between faces.
    return `<polygon points="${points}" style="fill:${color};stroke:${color}"/>`;
  }).join("");
  return `<svg ${attributes} viewBox="0 0 64 64" width="${size}" height="${size}"><g transform="rotate(-12 32 34)" stroke-width="0.6" stroke-linejoin="round">${faces}</g></svg>`;
};
const logo = () => `${gem(32)}A Real Engine`;

// The same on every page. `root` leads from the page to the website's folder.
const footer = (root) => `<footer>
  <div class="wide">
    <div class="pocket" data-gems="${root}">
      <p class="pocket-text" role="status">A Real Engine. As opposed to the other kind.</p>
    </div>
    <div class="end">
      <div class="about">
        <p class="name">${logo()}</p>
        <p>Open source under the <a href="${root}license.txt">MIT license</a>. Use it for anything, also for games you sell. The code is on <a href="https://github.com/sysoutch/arealengine">GitHub</a>.</p>
      </div>
      <nav aria-label="Guides">
        <p class="label">Guides</p>
${pages.map(([id, name]) => `        <a href="${root}docs/${id}.html">${name}</a>`).join("\n")}
      </nav>
      <a class="maker" href="https://urage.net/">
        <img src="${root}img/urage.webp" width="72" height="72" alt="">
        <span><span class="label">Made by URage</span>We got angry at other engines, so we built one.</span>
      </a>
    </div>
    <p class="small">All pictures and clips on this page come from the engine. The text is set in Ubuntu (<a href="${root}fonts/Ubuntu-license.txt">license</a>) and Hack (<a href="${root}fonts/Hack-Regular-license.txt">license</a>), the fonts of its editor, and the headings in Bricolage Grotesque (<a href="${root}fonts/BricolageGrotesque-license.txt">license</a>). The icons are from Phosphor (<a href="${root}icons/Phosphor-license.txt">license</a>). No gems were harmed in the making of this website.</p>
  </div>
</footer>`;

// What shows where a link to a page is shared: in chats, on social networks
// and in search results. The picture is made by tools/share.py.
const home = "https://arealengine.com/";
const share = (title, description, path) => `<meta property="og:type" content="website">
<meta property="og:site_name" content="A Real Engine">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:url" content="${home}${path}">
<meta property="og:image" content="${home}img/share.jpg">
<meta property="og:image:type" content="image/jpeg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="A meadow with a pond, pines and snowy hills, drawn by the engine. On it: A Real Engine, a game engine for 2D and 3D.">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${escape(title)}">
<meta name="twitter:description" content="${escape(description)}">
<meta name="twitter:image" content="${home}img/share.jpg">`;

const page = (id, title, body) => `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} – A Real Engine</title>
<meta name="description" content="${escape(about(id))}">
<link rel="canonical" href="${home}docs/${id ? `${id}.html` : ""}">
${share(`${title} – A Real Engine`, about(id), `docs/${id ? `${id}.html` : ""}`)}
<link rel="icon" href="../img/gem.svg" type="image/svg+xml">
<link rel="icon" href="../img/icon.png" sizes="64x64">
<link rel="apple-touch-icon" href="../img/icon-180.png">
<link rel="stylesheet" href="../css/site.css">
<script src="../js/site.js" defer></script>
</head>
<body class="docs-page">
<!-- Made by tools/update.mjs. Change the file in docs/ instead. -->
<a class="skip" href="#main">Skip to the content</a>
<header class="top">
  <a class="name" href="../">${logo()}</a>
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
${footer("../")}
</body>
</html>
`;

writeFileSync(join(site, "license.txt"), read(repository, "LICENSE"));

for (const [id, title] of pages) {
  writeFileSync(join(site, "docs", `${id}.html`), page(id, title, convert(read(repository, "docs", `${id}.md`))));
}

const guide = ([id, title]) => `<h2><a href="${id}.html">${title}</a></h2>\n<p>${abouts[id]}</p>`;
writeFileSync(
  join(site, "docs", "index.html"),
  page("", "Docs", ["<h1>Docs</h1>", ...pages.map(guide)].join("\n")),
);

// The styles are written in tools/scss and built into the one file that the
// pages load. Needs Sass: npm install -g sass
try {
  execFileSync("sass", [join(site, "tools", "scss", "site.scss"), join(site, "css", "site.css"), "--no-source-map", "--style=compressed"], { stdio: "inherit", shell: process.platform === "win32" });
} catch {
  console.error("The styles were not built, because Sass did not run. css/site.css stays as it was.");
}

// The setup is on GitHub, as the newest release. The page links to it and
// names its version and size, and download/latest.json tells the same to
// editors that look for a newer version. Without a connection, or before the
// first release, both stay as they are.
const releases = "https://api.github.com/repos/sysoutch/arealengine/releases/latest";
async function newestRelease() {
  try {
    const answer = await fetch(releases, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": "arealengine-website" },
      signal: AbortSignal.timeout(10000),
    });
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
    const found = await answer.json();
    const setup = found.assets.find((asset) => /^a-real-engine-[\d.]+-setup\.exe$/.test(asset.name));
    const version = found.tag_name.replace(/^v/, "");
    if (!setup || !/^\d+(\.\d+)*$/.test(version)) throw new Error("the newest release has no setup");
    return { version, bytes: setup.size, address: setup.browser_download_url };
  } catch (error) {
    console.error(`The download button was left as it was: ${error.message}`);
    return null;
  }
}
const release = await newestRelease();
if (release) {
  mkdirSync(join(site, "download"), { recursive: true });
  const latest = { version: release.version, bytes: release.bytes };
  writeFileSync(join(site, "download", "latest.json"), JSON.stringify(latest, null, 2) + "\n");
}

writeFileSync(join(site, "img", "gem.svg"), gem(64, 'xmlns="http://www.w3.org/2000/svg"') + "\n");

const first = join(site, "index.html");
writeFileSync(
  first,
  read(first).replace(/(<!-- code (\S+) -->)[\s\S]*?(<!-- end code -->)/g, (_, start, path, end) =>
    `${start}\n${block(read(repository, path), extname(path).slice(1))}\n${end}`)
    .replace(/<!-- footer -->[\s\S]*?<!-- end footer -->/, `<!-- footer -->\n${footer("")}\n<!-- end footer -->`)
    .replace(/<!-- logo -->[\s\S]*?<!-- end logo -->/, `<!-- logo -->${logo()}<!-- end logo -->`)
    .replace(/<!-- download -->[\s\S]*?<!-- end download -->/, (all) => {
      if (!release) return all;
      const { version, bytes, address } = release;
      const size = (bytes / 1e6).toFixed(0);
      return `<!-- download -->
      <p class="actions">
        <a class="button" href="${address}"><span class="icon windows" aria-hidden="true"></span>Download for Windows</a>
      </p>
      <p class="note">Version ${version}, ${size} MB, for Windows 10 and 11. Installs for you alone, without an administrator.</p>
      <!-- end download -->`;
    })
    .replace(/<!-- share -->[\s\S]*?<!-- end share -->/, (all) => {
      const page = read(first);
      const title = page.match(/<title>([^<]*)<\/title>/)[1];
      const description = page.match(/<meta name="description" content="([^"]*)">/)[1];
      return `<!-- share -->\n${share(unescape(title), unescape(description), "")}\n<!-- end share -->`;
    }),
);
