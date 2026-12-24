// Pictures of the same pages, drawn by three.js itself in Chrome:
//   node games/tools/three_pages/chrome.mjs <folder of three.js> <project folder> <picture folder> [page …]
// The folder is `node_modules/three` of any project that has it.
import { createServer } from "node:http";
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { inChrome, wait } from "../../../web/chrome.mjs";

const [three, project, pictures, ...wanted] = process.argv.slice(2);
const pages = fileURLToPath(new URL("pages", import.meta.url));
const names = wanted.length ? wanted : readdirSync(pages).map((file) => file.replace(".js", ""));
mkdirSync(pictures, { recursive: true });
const kinds = { ".js": "text/javascript", ".html": "text/html", ".png": "image/png", ".webp": "image/webp" };
const page = (name) => `<!doctype html><base href="/"><link rel="icon" href="data:,"><style>body{margin:0;overflow:hidden}canvas{display:block}</style>
<script type="importmap">{"imports":{"three":"/three/build/three.module.js","three/addons/":"/three/examples/jsm/"}}</script>
<body><script type="module" src="/pages/${name}.js"></script>`;
const server = createServer((request, answer) => {
  const { pathname } = new URL(request.url, "http://localhost");
  try {
    const [, first, ...rest] = decodeURIComponent(pathname).split("/");
    const body = first === "page" ? page(rest[0]) : readFileSync(join({ three, pages }[first] ?? join(project, first), ...rest));
    answer.writeHead(200, { "content-type": first === "page" ? "text/html" : kinds[extname(pathname)] ?? "application/octet-stream" }).end(body);
  } catch {
    answer.writeHead(404).end();
  }
}).listen(8471);
await Promise.all(names.map((name, i) => inChrome({ port: 9600 + i, name, size: [960, 540] }, async ({ send }) => {
  await send("Page.navigate", { url: `http://localhost:8471/page/${name}` });
  await wait(4500);
  writeFileSync(join(pictures, `${name}-three.png`), Buffer.from((await send("Page.captureScreenshot")).data, "base64"));
  return "drawn";
})));
server.close();
