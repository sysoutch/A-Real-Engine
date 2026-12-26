// Shows this website on this computer only: node website/tools/serve.mjs [port]
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { dirname, extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { libraryFolder } from "./assets.mjs";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
// On the server, the files of the library have an address of their own.
const LIBRARY = "/library/files/";
const library = libraryFolder();
const port = Number(process.argv[2] ?? 8090);
const types = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".woff2": "font/woff2",
  ".mp4": "video/mp4",
  ".mp3": "audio/mpeg",
  ".ogg": "audio/ogg",
  ".wav": "audio/wav",
  ".xml": "application/xml; charset=utf-8",
  ".md": "text/markdown; charset=utf-8",
  ".json": "application/json",
  ".txt": "text/plain; charset=utf-8",
};

createServer(async (request, response) => {
  try {
    const path = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
    const isLibrary = library && path.startsWith(LIBRARY);
    const folder = isLibrary ? normalize(library) : root;
    const inside = isLibrary ? path.slice(LIBRARY.length) : path;
    const file = normalize(join(folder, inside.endsWith("/") ? `${inside}index.html` : inside));
    if (!file.startsWith(folder + sep)) throw new Error("outside the website folder");
    const body = await readFile(file);
    response.writeHead(200, {
      "content-type": types[extname(file)] ?? "application/octet-stream",
      "cache-control": "no-cache",
    });
    response.end(body);
  } catch {
    response.writeHead(404, { "content-type": "text/plain" }).end("not found");
  }
}).listen(port, "127.0.0.1", () => console.log(`http://localhost:${port}`));
