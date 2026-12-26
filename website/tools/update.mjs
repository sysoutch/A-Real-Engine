// Makes the parts of the website that come from elsewhere: the guides from
// docs/, the scripts shown on the first page, the foot of every page, the
// styles from tools/scss, and what search engines and assistants read: the
// sitemap, llms.md, the changelog and a Markdown copy of every guide.
//   node website/tools/update.mjs
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync as write } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { libraryFolder } from "./assets.mjs";
import { faces, HUE as GEM_HUE, large, rust as gemForEditor, seams, small } from "./gem.mjs";

const site = dirname(dirname(fileURLToPath(import.meta.url)));
const repository = dirname(site);
// Another program, such as a virus scanner, may hold a file for a moment.
const writeFileSync = (path, text) => {
  for (let tries = 1; ; tries++) {
    try {
      return write(path, text);
    } catch (error) {
      if (tries > 20) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 100);
    }
  }
};
const read = (...path) => readFileSync(join(...path), "utf8").replaceAll("\r\n", "\n");

const pages = [
  ["projects", "Starting a project"],
  ["assistant", "Working with an assistant"],
  ["assistant-tools", "The assistant's tools"],
  ["visual-scripting", "Scripts without code"],
  ["scripting", "Scripting in Lua"],
  ["javascript", "Scripting in JavaScript and TypeScript"],
  ["threejs", "Games written for three.js"],
  ["csharp", "Scripting in C#"],
  ["rust", "Games in Rust"],
  ["script-api", "Script functions"],
  ["models", "3D models"],
  ["library", "The library"],
  ["objects", "Things and figures"],
  ["2d", "2D games"],
  ["animation", "Animation"],
  ["landscape", "Landscapes"],
  ["terrain", "Ground to dig in"],
  ["melting", "Rock that melts"],
  ["cameras", "Cameras for screens and maps"],
  ["walking", "Figures that find their way"],
  ["shaders", "Shaders"],
  ["worlds", "Worlds from text"],
  ["interface", "User interfaces"],
  ["questions", "Common questions"],
];

// What a search engine shows as the title of a guide.
const titles = {
  projects: "Start a 2D or 3D game from a preset and export it",
  assistant: "Make games with an AI assistant over MCP",
  "assistant-tools": "All MCP tools of the game editor",
  "visual-scripting": "Visual scripting: connect nodes instead of writing code",
  scripting: "Game scripting in Lua",
  javascript: "Game scripting in JavaScript and TypeScript",
  threejs: "Run three.js games on computers, phones and the web",
  csharp: "Game scripting in C#",
  rust: "Write a game in Rust, step by step",
  "script-api": "Lua, JavaScript and C# script functions",
  models: "3D models: glTF, low-poly versions and quality",
  library: "Free game assets in the editor: models, sounds and working things",
  objects: "Crates, doors, rocks and people made from numbers",
  "2d": "2D games with lights, shadows and pixel art",
  animation: "Character and sprite animation",
  landscape: "Grass, water, snow, roads and skies",
  terrain: "Terrain with caves, overhangs and digging",
  melting: "Rock that melts, with beams, lasers and plasma",
  cameras: "Minimaps, mirrors and security cameras",
  walking: "Pathfinding for enemies, helpers and crowds",
  shaders: "Write your own shaders in WGSL",
  worlds: "Build game worlds from text",
  interface: "Game menus, scores and health bars",
  questions: "Common questions about the free game engine",
};

// One line about each guide, for the list of guides and for shared links.
const abouts = {
  projects: "The hub, and the presets for game types, cameras and platforms. Start here.",
  assistant: "Let an assistant such as Claude build and play your game in the open editor while you watch.",
  "assistant-tools": "Everything an assistant can do in the editor, tool by tool.",
  "visual-scripting": "Make scripts with the mouse by connecting nodes, and watch them work while the game plays.",
  scripting: "How to write a first script, wait, react to touches and find mistakes.",
  javascript: "How a script looks in JavaScript, what TypeScript adds, vectors, waiting and several files.",
  threejs: "Which scripts for three.js run in the engine, what is different, and how they use the engine as well.",
  csharp: "What is different in C#, what you need for it, and the names of the functions.",
  rust: "A small game from an empty folder, and Rust together with the editor and scripts.",
  "script-api": "Every function and property that scripts can use, in one list.",
  models: "How to bring in glTF models, make them solid and use them in scripts.",
  library: "Free models, effects, sounds and things that already work, added with a double-click.",
  objects: "Crates, chests, doors, rocks, people and a crab that are built in, with their settings.",
  "2d": "Depth, lights and shadows for flat pictures, and one game smooth or as pixel art.",
  animation: "How characters and sprites move, and how rules switch between animations.",
  landscape: "Water, snow, grass and ground, mirror images, looks, shadows and quality.",
  terrain: "Ground with caves, tunnels and arches that players can dig in while the game runs.",
  melting: "Rock that glows, runs down and gets real holes, and ready-made weapons that do it.",
  cameras: "Cameras that draw into images, for screens, maps, mirrors and portraits, and layers that say who sees what.",
  walking: "Enemies and helpers walk around walls, up ramps and through doors, and past each other.",
  shaders: "How to write your own surfaces: liquids, glass, bullet holes and cloth, with light and shadows from the engine.",
  worlds: "Describe streams, roads, houses and woods in a text file and build the landscape with Via.",
  interface: "How to make menus, scores, health bars and sliders.",
  questions: "What it costs, where games run, what an AI assistant can do, and what is missing.",
};
const about = (id) => {
  if (!id) return "The guides of A Real Engine, a game engine for 2D and 3D games.";
  if (!abouts[id]) throw new Error(`add a line about docs/${id}.md to abouts`);
  return abouts[id];
};

// Search engines show a little more than one line.
const described = (id) =>
  id ? `${about(id)} A guide to A Real Engine, the free game engine for 2D and 3D.` : "Guides for A Real Engine, a free game engine for 2D and 3D: first steps, scripts with and without code, models, animation, landscapes, menus, and work with an AI assistant.";

const escape = (text) =>
  text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const unescape = (text) =>
  text.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&amp;", "&");

const words = {
  lua: "and break do else elseif end false for function if in local nil not or repeat return then true until while",
  cs: "base bool class double else false float for foreach if in int is new null override public return static string this true var void while yield",
  js: "as async await break case catch class const continue default delete do else export extends false finally for from function if import in instanceof let new null of return static super switch this throw true try typeof undefined var void while yield",
  ts: "any as async await boolean break case catch class const continue default delete do else export extends false finally for from function if implements import in instanceof interface let new null number of private public readonly return static string super switch this throw true try type typeof undefined var void while yield",
  rust: "as const continue else enum false fn for if impl in let match mod move mut pub return self struct true use while",
  wgsl: "const else false fn for if let loop override return struct true var while value image bool f32 i32 u32 vec2 vec3 vec4 vec2f vec3f vec4f mat4x4f",
  toml: "true false",
  ron: "true false",
  // Scripts made of nodes, as docs/visual-scripting.md writes them.
  markdown: "and else false go if not on or this true",
};

// What the line above a block of code says.
const languages = {
  lua: "Lua", cs: "C#", js: "JavaScript", ts: "TypeScript", rust: "Rust", wgsl: "WGSL", toml: "TOML", markdown: "Markdown", ron: "Scene file",
  prompt: "Prompt", "": "Command",
};

function highlight(code, language) {
  if (!words[language]) return escape(code);
  const known = new Set(words[language].split(" "));
  const note = { lua: "--[^\\n]*", toml: "#[^\\n]*", markdown: "#+ [^\\n]*" }[language] ?? "//[^\\n]*";
  const parts = new RegExp(`(${note})|("(?:\\\\.|[^"\\\\\\n])*")|([A-Za-z_]\\w*)|[\\s\\S]`, "g");
  return code.replace(parts, (all, comment, string, word) => {
    const kind = comment ? (language === "markdown" ? "k" : "c") : string ? "s" : word && known.has(word) ? "k" : "";
    return kind ? `<span class="${kind}">${escape(all)}</span>` : escape(all);
  });
}

const block = (code, language) =>
  `<pre tabindex="0"><code>${highlight(code.trimEnd(), language)}</code></pre>`;

// With a line above it. website/js/site.js adds the button that copies.
function listing(code, language) {
  if (!languages[language]) throw new Error(`add ${language} to languages`);
  return `<div class="listing"><div class="code-head"><span>${languages[language]}</span></div>${block(code, language)}</div>`;
}

function inline(text) {
  return text
    .split(/(`[^`]+`)/)
    .map((part) => {
      if (/^`.+`$/.test(part)) return `<code>${escape(part.slice(1, -1))}</code>`;
      return escape(part).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>");
    })
    .join("")
    .replace(/\[([^\]]+)\]\(#([\w-]+)\)/g, '<a href="#$2">$1</a>')
    .replace(/\[([^\]]+)\]\(([\w-]+)\.md(#[\w-]+)?\)/g, (_, name, id, part = "") => {
      if (!pages.some(([known]) => known === id)) throw new Error(`add docs/${id}.md to the list of pages`);
      return `<a href="${id}.html${part}">${name}</a>`;
    })
    .replace(/&lt;(https?:[^\s&]+)&gt;/g, '<a href="$1">$1</a>')
    .replace(/\[([^\]]+)\]\((https?:[^)]+)\)/g, '<a href="$2">$1</a>');
}

// Pictures and clips. In docs/ they are links into website/, so that GitHub
// shows them too: `![what it shows](picture "caption")`, and for a clip a
// picture that links to the film.
function sizeOf(path) {
  const data = readFileSync(path);
  const kind = data.toString("latin1", 12, 16);
  if (kind === "VP8X") return [data.readUIntLE(24, 3) + 1, data.readUIntLE(27, 3) + 1];
  if (kind === "VP8L") {
    const bits = data.readUInt32LE(21);
    return [(bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1];
  }
  return [data.readUInt16LE(26) & 0x3fff, data.readUInt16LE(28) & 0x3fff];
}

const smaller = (path) => {
  const small = path.replace(/\.webp$/, "-small.webp");
  return existsSync(join(site, small)) ? small : null;
};

const media = /^(\[)?!\[([^\]]+)\]\(\.\.\/website\/([\w/-]+\.webp) "([^"]+)"\)(?:\]\(\.\.\/website\/([\w/-]+\.mp4)\))?$/;

function figure([, , shows, picture, caption, film]) {
  const [width, height] = sizeOf(join(site, picture));
  const small = smaller(picture);
  const sizes = small ? ` srcset="../${small} 1000w, ../${picture} ${width}w" sizes="(min-width: 1320px) 960px, (min-width: 1024px) 70vw, 94vw"` : "";
  const image = `<img src="../${picture}"${sizes} width="${width}" height="${height}" loading="lazy" alt="${film ? "" : escape(shows)}">`;
  // Small windows are shown as large as they are in the editor, at most.
  const most = height > width * 0.8 ? 600 : Math.min(960, Math.round(width / 1.25));
  const inside = film
    ? `<div class="clip">${image}<video muted loop playsinline controls preload="none" poster="../img/clear.svg" width="${width}" height="${height}" aria-label="${escape(shows)}"><source src="../${film}" type="video/mp4"></video></div>`
    : `<a class="zoom" href="../${picture}">${image}</a>`;
  return `<figure${film ? " data-clips" : ""} style="max-width:${most}px">${inside}<figcaption>${inline(caption)}</figcaption></figure>`;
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
    const shown = media.exec(line);
    if (!line.trim()) {
      at++;
    } else if (shown) {
      out.push(figure(shown));
      at++;
    } else if (heading) {
      const level = heading[1].length;
      out.push(`<h${level} id="${slug(heading[2])}">${inline(heading[2])}</h${level}>`);
      at++;
    } else if (line.startsWith("```")) {
      const end = lines.indexOf("```", at + 1);
      if (end < 0) throw new Error(`a code block is not closed: ${line}`);
      out.push(listing(lines.slice(at + 1, end).join("\n"), line.slice(3).replace("csharp", "cs")));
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
      let code = false;
      // Belongs to the list: its points, and all that is indented below them,
      // also after an empty line.
      const goesOn = (index) => {
        while (index < lines.length && !lines[index].trim()) index++;
        return /^\s/.test(lines[index] ?? "") || (index === at && /^(- |\d+\. )/.test(lines[index]));
      };
      while (at < lines.length && (code || goesOn(at))) {
        const item = !code && /^(- |\d+\. )(.*)/.exec(lines[at]);
        if (item) items.push({ indent: item[1].length, lines: [item[2]] });
        else {
          const { indent, lines: own } = items.at(-1);
          own.push(lines[at].replace(new RegExp(`^\\s{0,${indent}}`), ""));
          if (own.at(-1).startsWith("```")) code = !code;
        }
        at++;
      }
      const first = Number.parseInt(line, 10);
      const show = ({ lines: own }) => {
        const simple = !own.some((part) => !part.trim() || part.startsWith("```"));
        return simple ? inline(own.map((part) => part.trim()).join(" ")) : convert(own.join("\n"));
      };
      out.push(`<${tag}${first > 1 ? ` start="${first}"` : ""}>${items.map((item) => `<li>${show(item)}</li>`).join("")}</${tag}>`);
    } else {
      const text = [];
      while (lines[at]?.trim() && !/^(#|```|\||- |\d+\. )/.test(lines[at])) text.push(lines[at++].trim());
      out.push(`<p>${inline(text.join(" "))}</p>`);
    }
  }
  return out.join("\n");
}

// The logo, see gem.mjs. All its colors come from one hue, `--gem-hue`, which the
// page can change. The file img/gem.svg and the page icons show it in gold.
const gem = (size, attributes = 'class="gem" aria-hidden="true"') => {
  const color = ({ saturation, lightness, turn }) => `hsl(calc(var(--gem-hue, ${GEM_HUE}) - ${turn}) ${saturation}% ${lightness}%)`;
  const lines = seams.map(({ from, to, faces: [one] }) => `<path d="M${from} ${to}" style="stroke:${color(faces[one])}"/>`).join("");
  const drawn = faces.map((face) => `<polygon points="${face.points.join(" ")}" style="fill:${color(face)}"/>`).join("");
  return `<svg ${attributes} viewBox="0 0 64 64" width="${size}" height="${size}"><g fill="none" stroke-width="0.8">${lines}</g>${drawn}</svg>`;
};
// The icon in the tab: the gem up close, in plain colors, because not everything
// that draws page icons knows variables. python website/tools/share.py draws
// the other files from it. The same lines are in index.html and play/index.html.
const pageIcon = () => gem(64, 'xmlns="http://www.w3.org/2000/svg"')
  .replaceAll(/hsl\(calc\(var\(--gem-hue, (\d+)\) - (\d+)\) /g, (_, hue, less) => `hsl(${hue - less} `)
  .replace('viewBox="0 0 64 64"', 'viewBox="2.5 2.5 59 59"');
const pageIcons = (root) => `<link rel="icon" href="${root}favicon.ico" sizes="48x48">
<link rel="icon" href="${root}img/favicon.svg" sizes="any" type="image/svg+xml">
<link rel="icon" href="${root}img/icon-192.png" sizes="192x192" type="image/png">
<link rel="apple-touch-icon" href="${root}img/icon-180.png">`;
const logo = () => `${gem(32)}A Real Engine`;

/** The last version of the editor without the Library tab. */
const LIBRARY_AFTER = "0.5.0";
const LIBRARY_KINDS = [["Play", "Ready to play"], ["Systems", "Systems"], ["Models", "Models", [["Things", "Things"], ["Nature", "Nature"], ["Figures", "Figures"], ["Vehicles", "Vehicles"]]], ["Effects", "Effects"], ["Materials", "Materials"], ["Sounds", "Sounds"], ["Music", "Music"]];

/** Leads on to the invitation of URage's server. */
const discord = "https://urage.net/discord/";

// The foot has five groups with plain names, which fit next to each other. Only the
// guides that most people look for are there; docs/ has all of them.
const footGroups = () => [
  ["Engine", "cube", [["#start", "Download"], ["#editor", "Editor"], ["#platforms", "Platforms"], ["changelog/", "What is new"], ["docs/questions.html", "Common questions"]]],
  ["Guides", "map-pin", [["docs/projects.html", "Start a project"], ["docs/assistant.html", "Work with an assistant"], ["docs/2d.html", "2D games"], ["docs/landscape.html", "Landscapes"], ["docs/models.html", "3D models"], ["docs/animation.html", "Animation"], ["docs/interface.html", "User interfaces"], ["docs/shaders.html", "Shaders"], ["docs/", "All guides"]]],
  ["Scripting", "code", [["docs/scripting.html", "Lua"], ["docs/javascript.html", "JavaScript"], ["docs/csharp.html", "C#"], ["docs/rust.html", "Rust"], ["docs/visual-scripting.html", "Nodes, without code"], ["docs/threejs.html", "Games for three.js"], ["docs/script-api.html", "All functions"]]],
  ["Library", "storefront", LIBRARY_KINDS.map(([kind, name]) => [`library/?kind=${kind.toLowerCase()}`, name])],
  ["Demo games", "pad", playable()],
];
const playable = () => [...read(join(site, "play/play.js")).matchAll(/\n  (\w+): \{ name: "([^"]+)"/g)].map(([, id, name]) => [`play/${id}/`, name]);

// The same on every page: a way down into a mine. `root` leads from the page
// to the website's folder.
const footer = (root) => {
  const icon = (name) => `<span class="icon ${name}" aria-hidden="true"></span>`;
  const group = (name, sign, links) => `        <div class="vein">
          <p class="label">${icon(sign)}${name}</p>
          <ul>
${links.map(([path, words]) => `            <li><a href="${root}${path}">${words}</a></li>`).join("\n")}
          </ul>
        </div>`;
  return `<div class="edge gems" aria-hidden="true"></div>
<footer>
  <div class="layer upper">
    <div class="wide">
      <div class="pocket" data-gems="${root}">
        <p class="pocket-text" role="status">A Real Engine. As opposed to the other kind.</p>
      </div>
      <div class="about">
        <p class="name">${logo()}</p>
        <p>Open source under the <a href="${root}license.txt">MIT license</a>. Use it for anything, also for games you sell.</p>
        <p class="actions"><a class="button" href="${root}#start">${icon("download")}Get the engine</a> <a class="button second" href="https://github.com/sysoutch/A-Real-Engine">${icon("github")}GitHub</a> <a class="button second" href="${discord}">${icon("discord")}Discord</a></p>
      </div>
    </div>
  </div>
  <div class="layer middle">
    <div class="wide">
      <nav class="veins" aria-label="Everything on this website">
${footGroups().map((one) => group(...one)).join("\n")}
      </nav>
    </div>
  </div>
  <div class="layer deep">
    <div class="wide">
      <a class="maker" href="https://urage.net/">
        <img src="${root}img/urage-small.webp" width="72" height="72" alt="">
        <span><span class="label">Made by URage</span>We got angry at other engines, so we built one.</span>
      </a>
      <div class="agents">
        <p class="label">${icon("robot")}For AI agents</p>
        <p><a href="${root}agents/">Start here</a>, then see <a href="${root}changelog/">what is new</a>. The same as Markdown: <a href="${root}agents.md">agents.md</a>, <a href="${root}changelog.md">changelog.md</a> and <a href="${root}llms.md">llms.md</a>, which links every guide.</p>
      </div>
      <p class="small">All pictures and clips on this page come from the engine. Text in Ubuntu (<a href="${root}fonts/Ubuntu-license.txt">license</a>) and Hack (<a href="${root}fonts/Hack-Regular-license.txt">license</a>), headings in Bricolage Grotesque (<a href="${root}fonts/BricolageGrotesque-license.txt">license</a>), icons from Phosphor (<a href="${root}icons/Phosphor-license.txt">license</a>). No gems were harmed in the making of this website.</p>
    </div>
  </div>
</footer>`;
};

// What shows where a link to a page is shared: in chats, on social networks
// and in search results. The picture is made by tools/share.py.
const home = "https://arealengine.com/";
// Each game and guide has one of its own there.
const FRONT = { file: "share", alt: "A meadow with a pond, pines and snowy hills, drawn by the engine. On it: A Real Engine, a game engine for 2D and 3D." };
const shared = ({ file }) => {
  if (!existsSync(join(site, "img", `${file}.jpg`))) throw new Error(`add ${file} to tools/share.py and run it`);
  return `${home}img/${file}.jpg`;
};
// AI agents often get nothing but the address of one page. In the head for
// programs, and in the foot, where it can be read.
const forAgents = [["For AI agents: start here", "agents.md"], ["Overview with links to all guides", "llms.md"], ["What is new in each version", "changelog.md"]]
  .map(([title, file]) => `<link rel="alternate" type="text/markdown" title="${title}" href="${home}${file}">`).join("\n");
const share = (title, description, path, type = "website", picture = FRONT) => `<meta property="og:type" content="${type}">
<meta property="og:site_name" content="A Real Engine">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:url" content="${home}${path}">
<meta property="og:image" content="${shared(picture)}">
<meta property="og:image:type" content="image/jpeg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${escape(picture.alt)}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${escape(title)}">
<meta name="twitter:description" content="${escape(description)}">
<meta name="twitter:image" content="${shared(picture)}">
${forAgents}`;

// The same facts for machines, as schema.org describes them. Only what the
// pages say themselves: no ratings, no invented numbers.
const data = (...things) =>
  `<script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@graph": things }).replaceAll("<", "\\u003c")}</script>`;
const maker = { "@type": "Organization", "@id": `${home}#maker`, name: "URage", url: "https://urage.net/", logo: `${home}img/urage.webp` };
const engine = { "@id": `${home}#engine` };

// When a file changed last, as the history of the repository knows it.
function changed(...paths) {
  const git = (...rest) => execFileSync("git", ["-C", repository, ...rest, "--", ...paths], { encoding: "utf8" }).trim();
  const today = new Date().toISOString().slice(0, 10);
  try {
    return git("status", "--porcelain") ? today : git("log", "-1", "--format=%cs") || today;
  } catch {
    return today;
  }
}

function guideData(id, title) {
  const path = `${home}docs/${id ? `${id}.html` : ""}`;
  const trail = [["A Real Engine", home], ["Docs", `${home}docs/`], ...(id ? [[title, path]] : [])];
  const things = [{
    "@type": "BreadcrumbList",
    itemListElement: trail.map(([name, item], index) => ({ "@type": "ListItem", position: index + 1, name, item })),
  }];
  if (!id) return data(...things);
  const markdown = read(repository, "docs", `${id}.md`);
  const pictures = markdown.split("\n").map((line) => media.exec(line)).filter(Boolean);
  if (id === "questions") {
    const parts = markdown.split(/^## /m).slice(1);
    things.push({
      "@type": "FAQPage",
      url: path,
      mainEntity: parts.map((part) => {
        const [question, ...rest] = part.split("\n");
        return { "@type": "Question", name: question, acceptedAnswer: { "@type": "Answer", text: plain(rest.join("\n")) } };
      }),
    });
  } else {
    things.push({
      "@type": "TechArticle",
      headline: titles[id],
      description: about(id),
      url: path,
      inLanguage: "en",
      dateModified: changed(`docs/${id}.md`),
      image: pictures.length ? pictures.map(([, , , picture]) => `${home}${picture}`) : shared({ file: `share/docs-${id}` }),
      author: maker,
      publisher: maker,
      about: { "@type": "SoftwareApplication", ...engine, name: "A Real Engine" },
    });
  }
  return data(...things);
}

const plain = (markdown) =>
  markdown.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1").replace(/[`*]/g, "").replace(/\s+/g, " ").trim();

// The setup is on GitHub, as the newest release. download/latest.json tells its
// version, size and checksum to editors that look for a newer version. Without a connection, or before the
// first release, it stays as it is.
//
// Editors before 0.5.0 read only `version` from latest.json. Newer ones
// download the setup and compare it with `bytes` and `sha256` before it runs,
// and show `news`. They build the address from the version themselves.
const releases = "https://api.github.com/repos/sysoutch/A-Real-Engine/releases/latest";
/** The SHA-256 of the setup, as GitHub counted it, and as the release workflow wrote it beside it. */
async function hashOf(found, setup) {
  const counted = setup.digest?.match(/^sha256:([0-9a-f]{64})$/)?.[1];
  const list = found.assets.find((asset) => asset.name === `${setup.name}.sha256`);
  const answer = list && (await fetch(list.browser_download_url, { signal: AbortSignal.timeout(10000) }));
  if (answer && !answer.ok) throw new Error(`GitHub answered ${answer.status} for the checksum`);
  const written = answer && (await answer.text()).match(/^\ufeff?([0-9a-f]{64})\s/i)?.[1].toLowerCase();
  if (counted && written && counted !== written) throw new Error("the setup is not the one that the workflow built");
  if (!counted && !written) throw new Error("the newest release has no checksum");
  return written ?? counted;
}

/** What is new, in at most six lines: the first point of every part of the release notes, then the second ones. */
function newsIn(notes) {
  const parts = [[]];
  for (const line of notes.split(/^## Installing/m)[0].split(/\r?\n/)) {
    const point = line.match(/^- (.+)/)?.[1];
    if (point) parts.at(-1).push(plain(point).replace(/\.$/, ""));
    else if (/^(\*\*|#)/.test(line)) parts.push([]);
  }
  const chosen = parts.flatMap((points, part) => points.map((text, place) => ({ text, place, part })));
  chosen.sort((a, b) => a.place - b.place || a.part - b.part);
  const kept = chosen.slice(0, 6).sort((a, b) => a.part - b.part || a.place - b.place);
  return kept.map(({ text }) => (text.length > 160 ? `${text.slice(0, 158).replace(/\s+\S*$/, "")}…` : text));
}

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
    return { version, bytes: setup.size, sha256: await hashOf(found, setup), news: newsIn(found.body ?? ""), day: found.published_at.slice(0, 10), notes: found.body ?? "" };
  } catch (error) {
    console.error(`The download button was left as it was: ${error.message}`);
    return null;
  }
}
const release = await newestRelease();
if (release) {
  const { day, notes, ...latest } = release;
  mkdirSync(join(site, "download"), { recursive: true });
  writeFileSync(join(site, "download", "latest.json"), JSON.stringify(latest, null, 2) + "\n");
  addToChangelog(latest.version, day, notes);
}

/** Puts a new release on top of CHANGELOG.md, with its notes. One that is there already stays as it is. */
function addToChangelog(version, day, notes) {
  const path = join(repository, "CHANGELOG.md");
  const text = read(path);
  if (text.includes(`\n## ${version}\n`)) return;
  const changes = notes.replaceAll("\r\n", "\n").split(/^(?:## Installing|\*\*Full Changelog)/m)[0]
    .replace(/^## What is new.*\n/m, "").replace(/^\*\*([^*\n]+)\*\*\n(?=- )/gm, "### $1\n\n").trim();
  const entry = `## ${version}\n\nReleased on ${day}.\n\n${changes}\n\n`;
  writeFileSync(path, text.replace(/^(?=## )/m, () => entry));
}

// The setup that the pages lead to. A click asks GitHub for the newest one
// (js/site.js), and this is what it gets if GitHub does not answer. So no page names
// a version or size, which could be old.
const known = JSON.parse(read(site, "download", "latest.json")).version;
const setup = `https://github.com/sysoutch/A-Real-Engine/releases/download/v${known}/a-real-engine-${known}-setup.exe`;
const setupButton = `<a class="button" data-setup href="${setup}"><span class="icon windows" aria-hidden="true"></span>Download for Windows</a>`;
/** In the bar at the top of every page. */
const setupLink = `<a class="get" data-setup href="${setup}" title="The newest version, for Windows"><span class="icon download" aria-hidden="true"></span>Download</a>`;

const page = (id, title, body) => `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${id ? titles[id] : "Docs: guides for the game engine"} – A Real Engine</title>
<meta name="description" content="${escape(described(id))}">
<link rel="canonical" href="${home}docs/${id ? `${id}.html` : ""}">
${share(`${id ? titles[id] : "Docs"} – A Real Engine`, about(id), `docs/${id ? `${id}.html` : ""}`, id ? "article" : "website", { file: id ? `share/docs-${id}` : "share/docs", alt: `${id ? titles[id] : "Guides for the game engine"}, next to a picture from ${id ? "this guide" : "the editor"}.` })}${id ? `\n<link rel="alternate" type="text/markdown" href="${id}.md">` : ""}
${guideData(id, title)}
${pageIcons("../")}
<link rel="stylesheet" href="../css/site.css">
<script src="../js/site.js" defer></script>
<script src="../js/motion.js" defer></script>
</head>
<body class="docs-page${id ? "" : " all-guides"}">
<!-- Made by tools/update.mjs. Change the file in docs/ instead. -->
<a class="skip" href="#main">Skip to the content</a>
<header class="top">
  <a class="name" href="../">${logo()}</a>
  <nav aria-label="Main">
    <a href="../#scripts">Scripts</a>
    <a href="../#editor">Editor</a>
    <a href="../#platforms">Platforms</a>
    <a href="../#start">Get started</a>
    <a href="../library/">Library</a>
    <a href="./">Docs</a>
    ${setupLink}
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

const guide = ([id, title], index) => `<li><img src="../img/docs/guides/${id}.webp" width="640" height="360" alt=""${index > 5 ? ' loading="lazy"' : ""}><h2><a href="${id}.html">${title}</a></h2><p>${abouts[id]}</p></li>`;
writeFileSync(
  join(site, "docs", "index.html"),
  page("", "Docs", ['<div class="guides-head"><h1>Docs</h1><p>Short guides with pictures. Start with the first one, or go straight to what you need.</p></div>', '<ul class="guides">', ...pages.map(guide), "</ul>"].join("\n")),
);

// Every guide as plain Markdown, for assistants and whoever likes it better.
const markdownOf = (id) => read(repository, "docs", `${id}.md`).replaceAll("](../website/", "](../");
for (const [id] of pages) writeFileSync(join(site, "docs", `${id}.md`), markdownOf(id));

// A page that looks like a guide, made from Markdown outside of docs/. Some
// programs that read websites for an AI open pages only, never a file of text.
const beside = ({ path, name, title, description, body, source, markdown }) => {
  const head = `<title>${title}</title>
<meta name="description" content="${description}">
<link rel="canonical" href="${home}${path}">
${share(title, description, path)}
<link rel="alternate" type="text/markdown" href="../${markdown}">
`;
  const made = page("", name, body)
    .replace(/<title>[\s\S]*?(?=<link rel="icon")/, () => head)
    .replace('class="docs-page all-guides"', 'class="docs-page"')
    .replace("Change the file in docs/ instead.", `Change ${source} instead.`)
    .replace('<a href="./">Docs</a>', '<a href="../docs/">Docs</a>')
    .replace(/<aside[\s\S]*?<\/aside>/, (aside) => aside.replaceAll('href="', 'href="../docs/'));
  mkdirSync(join(site, path), { recursive: true });
  writeFileSync(join(site, path, "index.html"), made);
};

// What is new in each version, for people and as Markdown.
const changelog = read(repository, "CHANGELOG.md");
writeFileSync(join(site, "changelog.md"), changelog);
{
  // Headings such as "Editor" come back in several versions, so their addresses begin with the version.
  let version = "";
  const body = convert(changelog.replace("# Changelog", "# What is new")).replace(/<h([23]) id="([^"]*)">/g, (_, level, id) => {
    if (level === "2") version = id;
    return `<h${level} id="${level === "2" ? id : `${version}-${id}`}">`;
  });
  beside({
    path: "changelog/", name: "What is new", title: "What is new – A Real Engine", body, source: "CHANGELOG.md", markdown: "changelog.md",
    description: "What changed in each version of A Real Engine, the free game engine for 2D and 3D, with the newest one first.",
  });
}
beside({
  path: "agents/", name: "For AI agents", title: "For AI agents – A Real Engine", source: "website/agents.md", markdown: "agents.md",
  body: convert(read(site, "agents.md")),
  description: "What an AI agent has to know to build games with A Real Engine: what to read, how to get ready, and how to work in the open editor.",
});

// The library. Its script shows the list that is online. The page itself has the
// names and lines of what was there when it was made, for search engines and
// whoever has no scripts. Without a copy of its repository they stay as they are.
{
  const place = join(site, "library", "index.html");
  const folder = libraryFolder();
  const before = existsSync(place) ? read(place).match(/<div class="shelves">[\s\S]*?<!-- end shelves -->/)?.[0] : undefined;
  const { entries } = folder ? JSON.parse(read(folder, "index.json")) : { entries: [] };
  const list = (kind) => `<ul>
${entries.filter(({ card }) => card.kind === kind).map(({ id, card }) => `<li id="${id}"><span class="name">${escape(card.name)}</span><p>${escape(card.about)}</p></li>`).join("\n")}
</ul>`;
  const shelf = ([kind, name, parts]) => `<section><h2>${name}</h2>${parts ? parts.map(([part, words]) => `<h3>${words}</h3>${list(part)}`).join("\n") : list(kind)}</section>`;
  const shelves = folder ? `<div class="shelves">\n${LIBRARY_KINDS.map(shelf).join("\n")}\n</div><!-- end shelves -->` : before;
  if (!shelves) throw new Error("the page of the library needs a copy of A-Real-Engine-Assets next to this repository");
  // Until a version with the tab is out, the page says so.
  const isOut = known.localeCompare(LIBRARY_AFTER, "en", { numeric: true }) > 0;
  const how = isOut ? "The Library tab of the editor adds them with a double-click." : "The next version of the editor gets a Library tab that adds them with a double-click.";
  const title = "Free game assets, ready to use – A Real Engine";
  const description = "Free models, effects, materials, sounds and music for games, and things that already work: doors with keys, coins, traps and moving platforms.";
  const picture = { file: "share/library", alt: "A door, a chest, a tree and a kart from the library of A Real Engine." };
  const head = `<title>${title}</title>
<meta name="description" content="${description}">
<link rel="canonical" href="${home}library/">
${share(title, description, "library/", "website", picture)}
`;
  const main = `<main id="main" class="wide library" data-library="${isOut ? "tab" : "soon"}">
<div class="library-head">
<div>
<h1>Library</h1>
<p>Free things for your game, in two styles. Many already work: a door that waits for its key, a chest that opens, a platform that moves. ${how}</p>
</div>
<img src="../img/docs/library-camp.webp" srcset="../img/docs/library-camp-small.webp 1000w, ../img/docs/library-camp.webp 1600w" sizes="(min-width: 1024px) 50vw, 100vw" width="1600" height="900" alt="Three people at a camp fire, with a locked door, a chest of gold, coins and trees" fetchpriority="high">
</div>
<div class="library-bar"><form role="search"><span class="icon search" aria-hidden="true"></span><input type="search" placeholder="Search the library" aria-label="Search the library" autocomplete="off" spellcheck="false"></form></div>
<div class="kinds" role="group" aria-label="Kinds"></div>
<div class="kinds parts" role="group" hidden></div>
<p class="library-status" role="status"></p>
${shelves}
</main>
<dialog class="entry" aria-labelledby="entry-name"></dialog>`;
  const made = page("", "Library", "")
    .replace(/<title>[\s\S]*?(?=<link rel="icon")/, () => head)
    .replace('class="docs-page all-guides"', 'class="library-page"')
    .replace("Change the file in docs/ instead.", "Change that file instead.")
    .replace('<a href="./">Docs</a>', '<a href="../docs/">Docs</a>')
    .replace('<a href="../library/">Library</a>', '<a href="./" aria-current="page">Library</a>')
    .replace('<script src="../js/motion.js" defer></script>', '<script src="../js/motion.js" defer></script>\n<script src="../js/library.js" defer></script>')
    .replace(/<div class="wide docs">[\s\S]*?<\/main>\n<\/div>/, () => main);
  mkdirSync(join(site, "library"), { recursive: true });
  writeFileSync(place, made);
}

// Games that are off the website for now, see `away` in play/play.js.
const playing = read(join(site, "play/play.js"));
const away = [...playing.matchAll(/\n  (\w+): \{ away: true,/g)].map(([, id]) => id);
const online = [...playing.matchAll(/\n  (\w+): \{ name: /g)].map(([, id]) => id);
{
  // The front page marks their buttons and pictures. The styles do the rest.
  const front = join(site, "index.html");
  const page = read(front).replace(/ data-away(?=[ >])/g, "")
    .replace(/<a class="button" (?=href="play\/(\w+)\/" data-start)/g, (tag, id) => away.includes(id) ? `${tag}data-away ` : tag)
    .replace(/<div class="slide[^>]*? (?=data-game="(\w+)")/g, (tag, id) => away.includes(id) ? `${tag}data-away ` : tag);
  if (page !== read(front)) writeFileSync(front, page);
}

const summary = `A free, open source game engine for 2D and 3D games. It has an editor for Windows, scripts in Lua, JavaScript, TypeScript or C# or made of nodes without code, and games that run on Windows and in browsers (WebGPU or WebGL2). It is written in Rust under the MIT license. An AI assistant can build and play games in the open editor through its MCP server.`;
writeFileSync(join(site, "llms.md"), `# A Real Engine

> ${summary}

- Website: ${home}
- Source code: https://github.com/sysoutch/A-Real-Engine
- Questions and feedback: ${discord} (Discord, for people)
- Games to try in a browser: ${online.map((id) => `${home}play/${id}/`).join(", ")}
- [For AI agents](${home}agents.md): how to work in the editor through its MCP server
- [Changelog](${home}changelog.md): what is new in each version
- [Library](${home}library/): free models, effects, materials, sounds and things that already work, for games. As data: https://assets.arealengine.com/index.json
- The engine is young. Android, Linux, macOS and iOS are planned and do not work yet.

## Guides

${pages.map(([id, title]) => `- [${title}](${home}docs/${id}.md): ${abouts[id]}`).join("\n")}

## Optional

- [All guides in one file](${home}llms-full.md)
- [License](${home}license.txt)
`);
writeFileSync(join(site, "llms-full.md"), [`# A Real Engine\n\n> ${summary}\n`, ...pages.map(([id]) =>
  markdownOf(id).replaceAll("](../", `](${home}`).replace(/\]\(([\w-]+\.md(?:#[\w-]+)?)\)/g, `](${home}docs/$1)`))].join("\n---\n\n"));

// The styles are written in tools/scss and built into the one file that the
// pages load. Needs Sass: npm install -g sass
try {
  // Sass prints them, because writing them itself fails now and then on Windows.
  const styles = execFileSync("sass", [join(site, "tools", "scss", "site.scss"), "--no-source-map", "--style=compressed"], { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], shell: process.platform === "win32" });
  writeFileSync(join(site, "css", "site.css"), styles);
} catch (error) {
  console.error(`The styles were not built, and css/site.css stays as it was: ${error.message}`);
}

writeFileSync(join(site, "img", "gem.svg"), gem(64, 'xmlns="http://www.w3.org/2000/svg"') + "\n");
writeFileSync(join(site, "img", "favicon.svg"), pageIcon() + "\n");
writeFileSync(join(site, "..", "crates", "real_editor", "src", "gem.rs"), gemForEditor());
const scripts = join(site, "js", "site.js");
const lettersIn = (name, rows) => `const ${name} = [\n${rows.map((row) => `  ${JSON.stringify(row).replace(",", ", ")},\n`).join("")}];\n`;
writeFileSync(scripts, readFileSync(scripts, "utf8").replace(/const SMALL_GEM = [\s\S]*?\n\];\nconst LARGE_GEM = [\s\S]*?\n\];\n/, () => lettersIn("SMALL_GEM", small) + lettersIn("LARGE_GEM", large)));

// The films on the first page, with what they show.
const films = (html) =>
  [...html.matchAll(/<video[^>]*aria-label="([^"]*)"[^>]*>\s*<source src="([^"]+)"[\s\S]*?<h3>([^<]*)<\/h3>/g)]
    .map(([, shows, film, name]) => ({ shows: unescape(shows), film, name: unescape(name) }));
const seconds = (film) => {
  // The length stands in the film's header, in units of its own.
  const bytes = readFileSync(join(site, film));
  const at = bytes.indexOf("mvhd") + 4;
  return Math.max(1, Math.round(bytes.readUInt32BE(at + 16) / bytes.readUInt32BE(at + 12)));
};

const homeData = (html) => {
  const description = unescape(html.match(/<meta name="description" content="([^"]*)">/)[1]);
  return data(
    maker,
    { "@type": "WebSite", "@id": `${home}#site`, name: "A Real Engine", alternateName: "arealengine.com", url: home, publisher: { "@id": maker["@id"] } },
    {
      "@type": "SoftwareApplication",
      ...engine,
      name: "A Real Engine",
      description,
      url: home,
      applicationCategory: "DeveloperApplication",
      applicationSubCategory: "Game engine",
      operatingSystem: "Windows 10, Windows 11",
      downloadUrl: setup,
      offers: { "@type": "Offer", price: 0, priceCurrency: "EUR" },
      isAccessibleForFree: true,
      license: "https://opensource.org/license/mit",
      image: `${home}img/share.jpg`,
      screenshot: [`${home}img/editor.webp`, `${home}img/hub.webp`, `${home}img/coin-rush.webp`],
      featureList: ["2D and 3D scenes", "Editor", "Lua, JavaScript, TypeScript and C# scripts", "Visual scripting with nodes", "Tilemaps", "Pathfinding", "Models from code", "2D sprites from 3D objects", "Games in the browser with WebGPU and WebGL2", "MCP server for AI assistants", "Physics", "Animation", "2D lights and shadows", "Water, grass, snow and roads"],
      author: { "@id": maker["@id"] },
      sameAs: "https://github.com/sysoutch/A-Real-Engine",
    },
    {
      "@type": "SoftwareSourceCode",
      name: "A Real Engine",
      codeRepository: "https://github.com/sysoutch/A-Real-Engine",
      programmingLanguage: ["Rust", "Lua", "C#"],
      license: "https://opensource.org/license/mit",
      targetProduct: engine,
    },
    ...films(html).map(({ shows, film, name }) => ({
      "@type": "VideoObject",
      name: `${name} – A Real Engine`,
      description: shows,
      contentUrl: `${home}${film}`,
      thumbnailUrl: `${home}${film.replace(".mp4", ".webp")}`,
      uploadDate: `${changed(`website/${film}`)}T00:00:00Z`,
      duration: `PT${seconds(film)}S`,
    })),
  );
};

// The first picture of a file in games/glyph_mine/art as text in its colors.
// Each row stands there twice: its letters, and the key of each one's color.
function letters(path) {
  const [head, picture] = read(repository, path).split(/^picture \d+\r?\n/m);
  const palette = head.match(/#[0-9a-f]{6}/g);
  const rows = picture.trimEnd().split(/\r?\n/).map((line) => {
    const wide = (line.length - 3) / 2;
    return [line.slice(1, 1 + wide), line.slice(2 + wide, 2 + 2 * wide)];
  });
  // The game leaves room at the side for figures that swing their arms.
  const left = Math.min(...rows.filter(([row]) => row.trim()).map(([row]) => row.search(/\S/)));
  const text = rows.filter(([row]) => row.trim()).map((both) => {
    const [row, keys] = both.map((part) => part.slice(left));
    let line = "";
    for (let at = 0, end; at < row.length; at = end) {
      end = at + 1;
      while (end < row.length && keys[end] === keys[at]) end += 1;
      const part = escape(row.slice(at, end));
      line += keys[at] === " " ? part : `<span style="color:${palette[parseInt(keys[at], 36)]}">${part}</span>`;
    }
    return line.trimEnd();
  });
  return `<pre aria-hidden="true">${text.join("\n")}</pre>`;
}

const first = join(site, "index.html");
writeFileSync(
  first,
  read(first).replace(/(<!-- code (\S+) -->)[\s\S]*?(<!-- end code -->)/g, (_, start, path, end) =>
    `${start}\n${block(read(repository, path), extname(path).slice(1))}\n${end}`)
    .replace(/(<!-- letters (\S+) -->)[\s\S]*?(<!-- end letters -->)/g, (_, start, path, end) => `${start}${letters(path)}${end}`)
    .replace(/<!-- footer -->[\s\S]*?<!-- end footer -->/, `<!-- footer -->\n${footer("")}\n<!-- end footer -->`)
    .replace(/<!-- logo -->[\s\S]*?<!-- end logo -->/, `<!-- logo -->${logo()}<!-- end logo -->`)
    .replace(/<!-- get -->[\s\S]*?<!-- end get -->/, `<!-- get -->${setupLink}<!-- end get -->`)
    .replace(/<!-- download first -->[\s\S]*?<!-- end download first -->/, `<!-- download first -->
      ${setupButton}
      <!-- end download first -->`)
    .replace(/<!-- setup -->[\s\S]*?<!-- end setup -->/, `<!-- setup -->The newest version, for Windows 10 and 11. <a href="changelog/">What is new</a><!-- end setup -->`)
    .replace(/<!-- download -->[\s\S]*?<!-- end download -->/, `<!-- download -->
      <p class="actions">
        ${setupButton}
      </p>
      <p class="note">The <a href="changelog/">newest version</a>, for Windows 10 and 11. Installs for you alone, without an administrator.</p>
      <!-- end download -->`)
    .replace(/<!-- share -->[\s\S]*?<!-- end share -->/, (all) => {
      const page = read(first);
      const title = page.match(/<title>([^<]*)<\/title>/)[1];
      const description = page.match(/<meta name="description" content="([^"]*)">/)[1];
      return `<!-- share -->\n${share(unescape(title), unescape(description), "")}\n${homeData(page)}\n<!-- end share -->`;
    }),
);

// The page for addresses that lead nowhere. It can show up at any depth, so
// everything in it is named from the top.
writeFileSync(join(site, "404.html"), `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Nothing here – A Real Engine</title>
<meta name="robots" content="noindex">
${pageIcons("/")}
<link rel="stylesheet" href="/css/site.css">
<script src="/js/site.js" defer></script>
<script src="/js/motion.js" defer></script>
</head>
<body class="docs-page lost-page">
<!-- Made by tools/update.mjs. -->
<header class="top">
  <a class="name" href="/">${logo()}</a>
  <nav aria-label="Main"><a href="/docs/">Docs</a><a href="/#start">Get started</a>${setupLink}</nav>
</header>
<main class="lost" id="main">
  <picture><source media="(max-width: 767px)" srcset="/img/hero/volcano-tall.webp"><img src="/img/hero/volcano-middle.webp" srcset="/img/hero/volcano-middle.webp 1440w, /img/hero/volcano.webp 2560w" sizes="100vw" width="1440" height="810" alt=""></picture>
  <div class="wide">
  <h1>Nothing here. Not even a loading screen.</h1>
  <p>This page does not exist, or it moved.</p>
  <p class="actions"><a class="button" href="/">To the first page</a> <a class="button second" href="/play/glyph_mine/">Play Glyph Mine instead</a></p>
  </div>
</main>
${footer("/")}
</body>
</html>
`);

// A page for each game, so that a link to it shows the game, also to whoever
// runs no scripts. They are copies of play/index.html with their own head.
const games = {
  coin_rush: ["Coin rush", "Collect the coins before the red ball gets you. Runs right in the browser, on phones too.", "An island in the sea with trees, coins on blocks of stone, the hero with a yellow cap and a red ball with spikes."],
  glyph_mine: ["Glyph Mine", "Everything in this dark mine is made of letters. Find the word that opens the door, right in the browser.", "A dark mine made of colored letters: walls in the light of torches, a hero with a yellow helmet and a gem."],
  platformer: ["Platformer", "Run, jump and collect coins in a 2D level with depth, light and shadows, smooth or as pixel art.", "A 2D level in front of snowy mountains: a hut with a straw roof, a palm, coins on grassy platforms and a red crab."],
  hybrid: ["Hybrid", "One small world in 3D, low poly, 2D, pixel art or colored letters, seen from every side. Change it while you play, right in the browser.", "One small world in its looks side by side: 3D, low poly, 2D, pixel art and colored letters."],
  meltdown: ["Meltdown", "Melt glowing holes into rock and free the crystals inside, right in the browser.", "A laser melts a hole into a rock, which glows while sparks fly."],
  gem_digger: ["Gem digger", "Dig tunnels into cliffs with a pickaxe and find the gems inside, right in the browser.", "A pickaxe in front of a blue river between cliffs with caves and an arch of rock."],
  car_maker: ["Car maker", "Build a kart, a sports car or a van from a few sliders, then drive it around an island and jump over the ramps, right in the browser.", "A red sports car on a road by the sea, and behind it a sailing ship, a jetty and a lighthouse."],
  ship_maker: ["Ship maker", "Give a sailing ship masts, cannons and colors, then take the wheel and sail it around the island, right in the browser.", "A pirate ship with tall masts on a blue sea, and a lighthouse behind it."],
  landscape: ["Landscape", "Fly over grass that bends, snow with trails and water with waves, right in the browser.", "High grass on the shore of a pond, a red ball in the water and snowy hills behind it."],
};
const template = read(join(site, "play/index.html"));
// Which version of each game belongs to this website, for tools/fetch_games.sh. Without those that are away.
const versions = [...playing.matchAll(/\n  (\w+): \{ name: .*?\bwasm: "(\w+)"/g)];
writeFileSync(join(site, "play/games.txt"), versions.map(([, id, version]) => `${id} ${version}\n`).join(""));
for (const [id, [name, about, alt]] of Object.entries(games)) {
  const path = `play/${id}/`;
  const title = `Play ${name} in the browser – A Real Engine`;
  const picture = { file: `share/${id}`, alt };
  const head = `<!-- Made by tools/update.mjs from play/index.html. -->
<base href="../">
<title>${title}</title>
<meta name="description" content="${escape(about)}">
<link rel="canonical" href="${home}${path}">
<link rel="manifest" href="${id}/manifest.json">
${share(`${name} – play it in the browser`, about, path, "website", picture)}
${away.includes(id) ? '<meta name="robots" content="noindex">' : data({ "@type": "VideoGame", name, description: about, url: `${home}${path}`, image: shared(picture), gamePlatform: "Web browser", applicationCategory: "Game", operatingSystem: "Any", isAccessibleForFree: true, offers: { "@type": "Offer", price: 0, priceCurrency: "EUR" }, author: maker })}
`;
  const made = template.replace('<html lang="en">', `<html lang="en" data-game="${id}">`).replace(/<title>[\s\S]*?(?=<link rel="icon")/, () => head);
  if (!made.includes(`data-game="${id}"`) || !made.includes(head)) throw new Error("play/index.html has another head now");
  writeFileSync(join(site, path, "index.html"), made);
  // On a phone's home screen the game opens without the browser around it.
  writeFileSync(join(site, path, "manifest.json"), `${JSON.stringify({ name, start_url: "./", scope: "./", display: "fullscreen", background_color: "#14161c", theme_color: "#14161c", icons: [{ src: "../../img/icon-192.png", sizes: "192x192", type: "image/png" }] }, null, 2)}\n`);
}

// Pages that have another name now.
for (const [old, now] of [["vehicle_maker", "car_maker"]]) {
  mkdirSync(join(site, "play", old), { recursive: true });
  writeFileSync(join(site, "play", old, "index.html"), `<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<title>${games[now][0]} – A Real Engine</title>
<link rel="canonical" href="${home}play/${now}/">
<meta http-equiv="refresh" content="0; url=../${now}/">
<p>This demo is now called <a href="../${now}/">${games[now][0]}</a>, and ships have <a href="../ship_maker/">one of their own</a>.</p>
</html>
`);
}

// What there is to find, for search engines.
const places = [
  ["", ["website/index.html", "website/img", "website/clips"]],
  ["docs/", ["docs"]],
  ["changelog/", ["CHANGELOG.md"]],
  ["library/", ["website/library/index.html"]],
  ["agents/", ["website/agents.md"]],
  ...pages.map(([id]) => [`docs/${id}.html`, [`docs/${id}.md`]]),
  ["play/", ["website/play/index.html"]],
  ...online.map((id) => [`play/${id}/`, [`website/play/${id}`, `website/img/share/${id}.jpg`]]),
];
const picturesOf = (path) => {
  const game = path.match(/^play\/(\w+)\/$/);
  if (game) return [`img/share/${game[1]}.jpg`];
  if (path.endsWith("/") || path === "") {
    return path ? [] : [...new Set([...read(first).matchAll(/<img[^>]* src="(img\/[\w-]+\.webp)"/g)].map(([, picture]) => picture))].filter((picture) => !/urage|bar/.test(picture));
  }
  return read(repository, "docs", path.slice(5).replace(".html", ".md")).split("\n")
    .map((line) => media.exec(line)).filter(Boolean).map(([, , , picture]) => picture);
};
writeFileSync(join(site, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
${places.map(([path, sources]) => `<url><loc>${home}${path}</loc><lastmod>${changed(...sources)}</lastmod>${picturesOf(path).map((picture) => `<image:image><image:loc>${home}${picture}</image:loc></image:image>`).join("")}</url>`).join("\n")}
</urlset>
`);
