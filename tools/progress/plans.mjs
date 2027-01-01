// What can be run. Every step has a name, a command, and how its output is read.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";

const PORT = 8095;
const FIRST_CHROME = 9451;
const GAME_MINUTES = 4;

const cargo = (name, about, ...args) => ({ name, about, command: ["cargo", ...args], kind: "cargo" });
const testing = (which) => [
  cargo("Build the tests", "Compiles everything that changed since the last time", "quick", ...which, "--no-run"),
  { name: "Tests", about: "Runs the tests of one crate after the other", command: ["cargo", "quick", ...which, "--no-fail-fast"], kind: "tests" },
];

export const plans = {
  full: {
    help: "full                      everything before a push: style, Clippy and all tests",
    make: () => ({
      title: "Full test run",
      steps: [
        cargo("Style", "Looks whether the code is laid out as rustfmt does it", "fmt", "--check"),
        cargo("Clippy", "Looks for common mistakes in all crates", "clippy", "--workspace", "--all-targets"),
        ...testing(["--workspace"]),
      ],
    }),
  },
  crates: {
    help: "crates <name ...>         the tests of some crates, after a small change",
    make: (names) => ({ title: `Tests of ${names.join(", ")}`, steps: testing(names.flatMap((name) => ["-p", name])) }),
  },
  games: {
    help: "games [name ...]          plays the games of dist/web in Chrome, with WebGPU and WebGL",
    make: (names, { root, pictures }) => {
      const web = join(root, "dist", "web");
      const built = existsSync(web) ? readdirSync(web).filter((name) => existsSync(join(web, name, "index.html"))) : [];
      return {
        title: "Games in Chrome",
        server: [process.execPath, join(root, "web", "serve.mjs"), String(PORT)],
        steps: (names.length ? names : built).map((name) => ({
          name,
          about: "Opens the game as on a phone, plays it with two fingers and looks at the picture",
          command: [process.execPath, join(root, "web", "check.mjs"), `http://localhost:${PORT}`, pictures, String(FIRST_CHROME), name],
          kind: "game",
          minutes: GAME_MINUTES,
        })),
      };
    },
  },
  build: {
    help: "build [name ...]          builds games of real_demos for browsers; without names the player for exported games",
    make: (names, { root }) => {
      const script = join(root, "web", "build.ps1");
      const step = (name, about, ...rest) => ({ name, about, command: ["pwsh", "-NoProfile", "-File", script, ...rest], kind: "cargo" });
      return {
        title: names.length ? "Games for browsers" : "Player for browsers",
        steps: names.length
          ? names.map((name) => step(name, "Compiles the game for browsers, as small as possible", "-Example", name, "-Package", "real_demos"))
          : [step("Player", "Compiles the player that exported games bring along", "-Player")],
      };
    },
  },
  command: {
    help: 'command "<name>" <...>    any other command',
    make: ([name, ...command]) => ({ title: name, steps: [{ name, about: command.join(" "), command, kind: "cargo" }] }),
  },
};
