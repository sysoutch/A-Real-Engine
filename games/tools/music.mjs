// Makes the music of the games with the Beat Maker of URage Tools, which runs
// in a browser: https://urage.net/tools/audio/beat-maker/
//   node games/tools/music.mjs [name]...          makes the sound files
//   node games/tools/music.mjs --new <name>...    first writes another song
// A song is a project of the Beat Maker in games/tools/music. Open it there under
// Project, change it, download it to the same place, and run this again.
// Needs Chrome and ffmpeg. BEAT_MAKER is the address of another copy of it.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { inChrome, wait } from "../../web/chrome.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
const WEBSITE = join(root, "../a-real-engine-website/site");
const address = process.env.BEAT_MAKER ?? "https://urage.net/tools/audio/beat-maker/tool.html";

// How a new song is made: the genre, tempo and key, how loud each lane is, and
// the parts, which start over at the end without an outro. `seed` picks the
// notes: another number is another song.
const soft = { kick: 0.5, snare: 0.4, clap: 0.3, hats: 0.3, perc: 0.35, bass: 0.7, chord: 0.8, fx: 0.15 };
const songs = {
  coin_rush: {
    file: "games/coin_rush/sounds/music.ogg", genre: "disco", bpm: 116, key: "G major", seed: 11, mix: soft,
    parts: [["groove", 8, "A"], ["drop", 8, "B"], ["break", 4, "A", "keys"], ["groove", 8, "B"]],
  },
  platformer: {
    file: "crates/real_demos/src/platformer/music.ogg", genre: "chiptune", bpm: 124, key: "C major", seed: 5, mix: { ...soft, chord: 0.6, bass: 0.6 },
    parts: [["groove", 8, "A"], ["groove", 8, "B"], ["break", 4, "A", "keys"], ["drop", 8, "B"]],
  },
  landscape: {
    file: "crates/real_engine/examples/landscape/music.ogg", genre: "lofi", bpm: 76, key: "F major", seed: 3, mix: { ...soft, kick: 0.3, snare: 0.2, clap: 0, hats: 0.18, perc: 0.2, bass: 0.22, chord: 0.95, fx: 0 },
    parts: [["break", 4, "A", "keys"], ["groove", 8, "A"], ["break", 4, "B", "keys"], ["groove", 8, "B"]],
  },
  glyph_mine: {
    file: "games/glyph_mine/sounds/music.ogg", genre: "synthwave", bpm: 96, key: "D minor", seed: 8, mix: { ...soft, kick: 0.4, snare: 0.25, clap: 0, hats: 0.2 },
    parts: [["break", 4, "A", "keys"], ["groove", 8, "A"], ["drop", 8, "B"], ["break", 4, "B", "keys"], ["groove", 8, "A"]],
  },  hybrid: {
    file: "games/hybrid/sounds/music.ogg", genre: "lofi", bpm: 98, key: "D major", seed: 21, mix: { ...soft, kick: 0.45, snare: 0.3, clap: 0, hats: 0.24, bass: 0.5 },
    parts: [["groove", 8, "A"], ["break", 4, "A", "keys"], ["groove", 8, "B"], ["drop", 8, "B"]],
  },
  race: {
    file: "games/race/sounds/music.ogg", genre: "synthwave", bpm: 118, key: "A minor", seed: 34, mix: { ...soft, kick: 0.5, snare: 0.35, clap: 0, hats: 0.28, bass: 0.65 },
    parts: [["groove", 8, "A"], ["drop", 8, "B"], ["break", 4, "B", "keys"], ["groove", 8, "B"], ["drop", 8, "A"]],
  },
};

// Runs in the page of the Beat Maker.
const compose = ({ genre, bpm, key, seed, mix, parts, title }) => {
  const usual = Math.random;
  let state = seed;
  Math.random = () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const { A, B } = BeatTrack.nextTrack({ genre });
  const voice = BeatGrooves.voiceKey?.(key);
  Math.random = usual;
  for (const pattern of [A, B]) {
    Object.assign(pattern, { bpm, name: title });
    if (voice) Object.assign(pattern, { bass: voice.bass, chords: voice.chords, keyName: key });
    for (const [lane, volume] of Object.entries(mix)) pattern.lanes[lane].volume = volume;
  }
  const sections = parts.map(([kind, bars, pattern, style]) => ({ kind, bars, pattern, ...(style ? { style } : {}) }));
  const project = { patterns: { A, B }, activePattern: "A", chainMode: false, playMode: "track", track: { shape: "custom", seed, sections } };
  return JSON.stringify(normalizeProject(project), null, 1);
};

// Plays the song twice and keeps the second time: what still rings at the end
// is then heard at the start, and nobody notices where it begins again.
const render = async (text) => {
  const project = normalizeProject(JSON.parse(text));
  const seconds = trackSeconds(project);
  project.track.sections = [...project.track.sections, ...project.track.sections];
  const sound = new Uint8Array(await (await renderBeatWav(project, "track")).arrayBuffer());
  const start = 44 + Math.round(seconds * 44100) * 4;
  window.sound = sound.subarray(start, start + Math.round(seconds * 44100) * 4);
  return { seconds, size: window.sound.length };
};
const PIECE = 3 << 20;
const piece = (from, length) => btoa(Array.from(window.sound.subarray(from, from + length), (byte) => String.fromCharCode(byte)).join(""));

const ffmpeg = (...options) => {
  const done = spawnSync("ffmpeg", ["-hide_banner", "-y", ...options], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(done.error?.message ?? done.stderr);
  return done.stderr;
};
// As loud as other games have it behind their sounds.
const LOUDNESS = -20;

const names = process.argv.slice(2).filter((name) => name !== "--new");
const fresh = process.argv.includes("--new");
const found = await Promise.all(Object.entries(songs).filter(([name]) => !names.length || names.includes(name)).map(([name, song], index) => inChrome({ port: 9471 + index, name, size: [1280, 800] }, async ({ send, run }) => {
  await send("Page.navigate", { url: address });
  for (let tries = 0; tries < 60 && !(await run(`typeof renderBeatWav === "function" && typeof normalizeProject === "function" && !!window.BeatTrack && document.readyState === "complete"`)); tries++) await wait(250);
  const project = join(root, `games/tools/music/${name}.json`);
  if (fresh || !existsSync(project)) {
    const text = await run(`(${compose})(${JSON.stringify({ ...song, title: name.replace("_", " ") })})`);
    if (!text) throw new Error("the Beat Maker wrote no song");
    mkdirSync(dirname(project), { recursive: true });
    writeFileSync(project, `${text}\n`);
  }
  const { seconds, size } = await run(`(${render})(${JSON.stringify(readFileSync(project, "utf8"))})`);
  const pieces = [];
  for (let from = 0; from < size; from += PIECE) pieces.push(Buffer.from(await run(`(${piece})(${from}, ${PIECE})`), "base64"));
  const folder = mkdtempSync(join(tmpdir(), "real-music-"));
  try {
    const raw = join(folder, "music.raw");
    writeFileSync(raw, Buffer.concat(pieces));
    const input = ["-f", "s16le", "-ar", "44100", "-ac", "2", "-i", raw];
    const measured = ffmpeg(...input, "-af", "ebur128=peak=true", "-f", "null", "-");
    const loud = Number(measured.match(/I:\s+(-?[\d.]+) LUFS\s+Threshold[\s\S]*$/)[1]);
    const file = join(root, song.file);
    mkdirSync(dirname(file), { recursive: true });
    ffmpeg(...input, "-af", `volume=${LOUDNESS - loud}dB`, "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "3", file);
    // To listen to on the website, whose folder lies next to this one. Not every browser plays ogg.
    if (existsSync(WEBSITE)) {
      mkdirSync(join(WEBSITE, "music"), { recursive: true });
      ffmpeg("-i", file, "-map_metadata", "-1", "-c:a", "libmp3lame", "-b:a", "128k", join(WEBSITE, `music/${name}.mp3`));
    }
    return `${seconds.toFixed(1)} s, ${Math.round(statSync(file).size / 1024)} KB, was ${loud} LUFS`;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
})));
process.exit(found.some(Boolean) ? 1 : 0);
