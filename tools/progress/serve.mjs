// Shows the page of run.mjs at an address, for viewers that do not let a page from the
// disk read the files beside it. In a browser, opening the file is enough.
//   node tools/progress/serve.mjs [port]
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { dirname, extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const folder = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "progress");
const port = Number(process.argv[2] ?? 8096);
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".png": "image/png" };

createServer(async (request, response) => {
  try {
    const path = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
    const file = normalize(join(folder, path === "/" ? "index.html" : path));
    if (!file.startsWith(folder + sep) || !types[extname(file)]) throw new Error("not a part of the page");
    const body = await readFile(file);
    response.writeHead(200, { "content-type": types[extname(file)], "cache-control": "no-store" }).end(body);
  } catch {
    response.writeHead(404).end("not found");
  }
}).listen(port, "127.0.0.1", () => console.log(`http://localhost:${port}`));
