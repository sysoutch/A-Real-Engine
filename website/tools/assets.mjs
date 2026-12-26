// Finds the files of the library on this computer: a copy of the repository
// A-Real-Engine-Assets next to this one, or the folder in REAL_LIBRARY.
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export function libraryFolder() {
  const right = (folder) => folder && existsSync(join(folder, "index.json"));
  if (right(process.env.REAL_LIBRARY)) return process.env.REAL_LIBRARY;
  let folder = dirname(fileURLToPath(import.meta.url));
  for (let up = dirname(folder); up !== folder; folder = up, up = dirname(up)) {
    const beside = join(up, "a-real-engine-assets");
    if (right(beside)) return beside;
  }
  return null;
}
