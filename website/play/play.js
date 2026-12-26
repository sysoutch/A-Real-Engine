// Starts one of the games in this folder. Each has a page of its own, such as
// play/coin_rush/, and index.html?game=coin_rush plays it inside other pages.
// Add &style=low+poly or &style=pixel+art to start in that style, and &webgl to try it without WebGPU, as in older browsers.

// `wasm` names the version of the game, see `program`, and `size` is its size
// in bytes. It only moves the loading bar. `back`
// is the color behind the picture that the visitor clicked. `without` names
// settings that change nothing in this game.
// Most games draw their own stick for fingers. `parts` belong to
// the game, whatever the visitor chose: letters cannot be read in a smaller
// picture. `dark` is for a dark `back`, and `ascii` makes everything around
// the game of letters too. `picture` is one of img/hero, behind the loading bar.
// `away` takes a game off the website: its page then says that it comes back, and neither the server
// nor GitHub gets its program. Take the word out, run update.mjs, and the game is back everywhere.
const FLAT = ["shadows", "water", "snow", "plants", "ground", "soft edges", "corner shade", "reflections", "clouds", "models", "textures"];
const games = {
  coin_rush: { name: "Coin rush", sky: true, style: "low poly", size: 50168134, wasm: "425aaf53e60134db", back: "#3a1410", picture: "volcano", escape: true },
  platformer: { name: "Platformer", sky: true, style: "pixel art", size: 19592884, wasm: "84cc5438ff1a7fc4", back: "#101a3c", picture: "ruins", without: FLAT, touch: { sides: true, jump: true } },
  glyph_mine: { name: "Glyph Mine", size: 40402604, wasm: "51b33f2ead216874", back: "#050406", dark: true, ascii: true, escape: true, without: [...FLAT, "resolution"], parts: { resolution: "high" } },
  hybrid: { name: "Hybrid", right: true, low: true, size: 42346999, wasm: "4e5c5dc6cfed1ac2", back: "#1d3440", picture: "looks", mouse: true, escape: true },
  meltdown: { name: "Meltdown", right: true, style: "low poly", size: 38508630, wasm: "10313760b3c463f9", back: "#2a1a14", picture: "melt", mouse: true, sky: true, escape: true },
  gem_digger: { name: "Gem digger", right: true, style: "low poly", size: 39597085, wasm: "b0b045f351801300", back: "#1d3440", picture: "river", mouse: true, sky: true, escape: true },
  car_maker: { name: "Car maker", half: true, style: "low poly", size: 24167437, wasm: "98820fba58e7af2d", back: "#1d3440", picture: "vehicles", sky: true, escape: true },
  ship_maker: { name: "Ship maker", half: true, style: "low poly", size: 24161006, wasm: "e032d71dc108d0f2", back: "#1d3440", picture: "ship", sky: true, escape: true },
  landscape: { name: "Landscape", style: "low poly", size: 14099843, wasm: "6f74afd936398a3b", back: "#3c2a44", picture: "sunset", mouse: true, sky: true, touch: { stick: true, places: 10 } },
};

const parameters = new URLSearchParams(location.search);
const wanted = document.documentElement.dataset.game ?? parameters.get("game") ?? "";
const id = Object.hasOwn(games, wanted) ? wanted : "glyph_mine";
// Older links lead to the page of the game, so that whoever copies the address
// shares the one that shows the game.
if (id === wanted && !document.documentElement.dataset.game && window.top === window) {
  parameters.delete("game");
  const rest = parameters.toString();
  location.replace(`${id}/${rest && `?${rest}`}`);
  await new Promise(() => {});
}
const game = games[id];
const message = document.getElementById("message");
const bar = document.getElementById("bar");

document.title = `${game.name} – A Real Engine`;
message.textContent = `Loading ${game.name}`;
document.documentElement.style.setProperty("--back", game.back);
if (game.dark || game.picture) document.documentElement.style.setProperty("--ink", "#f3f6f8");
if (game.picture) {
  const phone = matchMedia("(max-width: 767px) and (orientation: portrait)").matches;
  const picture = Object.assign(document.createElement("img"), { alt: "", src: `../img/hero/${game.picture}-${phone ? "tall" : "middle"}.webp` });
  // It fades in once it is there. Without it the plain color stays.
  picture.decode().then(() => picture.classList.add("here"), () => picture.remove());
  document.getElementById("status").prepend(picture);
}
if (game.away) {
  document.title = `${game.name} is coming back soon – A Real Engine`;
  message.textContent = `${game.name} is coming back soon`;
  bar.remove();
  const others = Object.entries(games).filter(([, other]) => !other.away);
  const links = others.map(([other, { name }]) => Object.assign(document.createElement("a"), { href: `${other}/`, target: "_top", textContent: `Play ${name}` }));
  const row = Object.assign(document.createElement("p"), { id: "others" });
  row.append(...links, Object.assign(document.createElement("a"), { href: "../", target: "_top", textContent: "To the first page" }));
  message.after(Object.assign(document.createElement("p"), { textContent: "It is getting new 3D models. Until then, try one of these:" }), row);
  // Nothing below this line runs: there is no program to load.
  await new Promise(() => {});
}
// A bar of letters: [#########---------------] 38%
const letters = Object.assign(document.createElement("p"), { id: "letters" });
letters.setAttribute("aria-hidden", "true");
function progress(part) {
  bar.value = part;
  const full = Math.round(part * 24);
  letters.textContent = `[${"#".repeat(full)}${"-".repeat(24 - full)}] ${String(Math.round(part * 100)).padStart(3)}%`;
}
if (game.ascii) {
  document.documentElement.classList.add("ascii");
  bar.after(letters);
}
progress(0);

// The engine reads the style from here, and writes it when the game changes it.
document.documentElement.dataset.style = parameters.get("style") ?? "stylized";

if (parameters.has("webgl")) {
  Object.defineProperty(navigator, "gpu", { value: undefined });
}

// The engine takes every key and the mouse wheel for itself. On a page, Tab has
// to lead out of the game again and the wheel has to scroll. In games without a
// menu, Escape would end the game for good.
for (const type of ["keydown", "keyup"]) {
  window.addEventListener(type, (event) => {
    if (event.key === "Tab" || (event.key === "Escape" && !game.escape)) {
      event.stopImmediatePropagation();
    }
  }, { capture: true });
}
window.addEventListener("wheel", (event) => event.stopImmediatePropagation(), { capture: true, passive: true });

// Counts the pictures the game draws. The game asks the browser for every
// picture through requestAnimationFrame, so counting those calls counts its
// pictures, and a game that stops for a moment shows as a lower number.
let drawn = 0;
const ask = window.requestAnimationFrame.bind(window);
window.requestAnimationFrame = (draw) => ask((time) => {
  drawn += 1;
  draw(time);
});

// A large number in a few letters: 1234567 becomes 1.2M.
function short(number) {
  if (number >= 1e6) return `${(number / 1e6).toFixed(1)}M`;
  if (number >= 1e4) return `${Math.round(number / 1e3)}k`;
  if (number >= 1e3) return `${(number / 1e3).toFixed(1)}k`;
  return String(number);
}

const QUALITIES = [["auto", "Auto"], ["lowest", "Lowest"], ["low", "Low"], ["medium", "Medium"], ["high", "High"], ["ultra", "Ultra"]];
const LOW_TO_HIGH = [["low", "Low"], ["medium", "Medium"], ["high", "High"]];
const LOW_TO_ULTRA = [...LOW_TO_HIGH, ["ultra", "Ultra"]];
const SWITCH = [["off", "Off"], ["high", "On"]];
// The parts of the picture with a setting of their own: the engine's name, the
// name here, the icon, what can be chosen, and what it does.
const PARTS = [
  ["resolution", "Resolution", "frame-corners", [["low", "50%"], ["medium", "75%"], ["high", "100%"]], "How much of the window's width and height is drawn"],
  ["antialiasing", "Antialiasing", "line-segments", [["off", "Off"], ["low", "Fast"], ["high", "4x"], ["ultra", "Best"]], "Edges without stairs. Changing it takes a moment"],
  ["shadows", "Shadows", "circle-half", [["off", "Off"], ...LOW_TO_ULTRA], "How sharp shadows are"],
  ["corner shade", "Corners", "cube-focus", SWITCH, "Darker corners, where little light gets in"],
  ["water", "Water", "waves", LOW_TO_HIGH, "Ripples, foam, and the light that waves throw on the ground"],
  ["reflections", "Reflections", "flip-vertical", [["off", "Off"], ["medium", "Medium"], ["high", "High"], ["ultra", "Ultra"]], "Mirror images on water and polished things. From High on also of what is off the screen"],
  ["snow", "Snow", "snowflake", LOW_TO_HIGH, "Bumps, cracks deep in the ice, and glitter"],
  ["plants", "Grass", "plant", LOW_TO_HIGH, "How much grass is drawn"],
  ["ground", "Ground", "mountains", LOW_TO_ULTRA, "Stones that stand out of the ground"],
  ["soft edges", "Soft edges", "intersect", [["off", "Off"], ["low", "Low"], ["high", "High"], ["ultra", "Ultra"]], "Colors run into each other where things touch. High and Ultra cost a lot"],
  ["clouds", "Clouds", "cloud", LOW_TO_ULTRA, "How fine clouds are"],
  ["glow", "Glow", "sparkle", SWITCH, "What is bright shines over its edges"],
  ["models", "Models", "polygon", LOW_TO_ULTRA, "How far away models keep all their triangles"],
  ["textures", "Textures", "image", [["quarter", "Quarter"], ["half", "Half"], ["full", "Full"]], "How large the pictures on models are"],
].filter(([name]) => !game.without?.includes(name));
const VIEWS = [["material", "Material"], ["solid", "Solid"], ["wire", "Wireframe"]];
const OWN = ["own", "Game's own"];
const MOODS = [OWN, ...["Natural", "Vivid", "Warm", "Cold", "Cinematic", "Dreamy", "Noir", "Retro"].map((name) => [name, name])];
const SKIES = [OWN, ...["Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora", "Candy"].map((name) => [name, name])];
const FIXES = [["on", "On"], ["off", "Off"]];
const VOLUMES = [["0", "Off"], ["0.25", "25%"], ["0.5", "50%"], ["0.75", "75%"], ["1", "100%"]];
const fingers = matchMedia("(hover: none) and (pointer: coarse)").matches;

const recall = (name) => {
  try { return localStorage.getItem(name); } catch { return null; /* A private window may refuse. */ }
};
const remember = (name, value) => {
  try { localStorage.setItem(name, value); } catch { /* It still holds for this visit. */ }
};
// "shadows=low;glow=off", as the engine writes and reads it.
const readParts = (text) => new Map((text ?? "").split(";").filter((part) => part.includes("=")).map((part) => part.split("=")));

// The quality the visitor chose last, or "auto": on a phone it starts low and goes
// up while the game is fast, on a computer it starts high and goes down.
function quality() {
  const saved = recall("quality");
  return QUALITIES.some(([name]) => name === saved) ? saved : "auto";
}
// The game reads this from the page, see `follow_page_quality` in the engine.
document.documentElement.dataset.quality = parameters.get("quality") ?? quality();
// Noted while a game starts, and gone when it runs or when the visitor leaves.
// If it is still there, the browser gave up on this game the last time.
const gaveUp = recall("starting") === id && !parameters.has("quality");
if (gaveUp) document.documentElement.dataset.quality = "lowest";
remember("starting", id);
const started = () => { try { localStorage.removeItem("starting"); } catch { /* It was never written. */ } };
window.addEventListener("pagehide", started);
// Parts that the visitor set on their own.
const own = readParts(gaveUp ? "" : parameters.get("parts") ?? recall("qualityParts"));
const shareParts = () => {
  document.documentElement.dataset.qualityParts = [...new Map([...own, ...Object.entries(game.parts ?? {})])].map((part) => part.join("=")).join(";");
};
shareParts();
// See `follow_page_view` in the engine.
document.documentElement.dataset.view = VIEWS.some(([name]) => name === parameters.get("view")) ? parameters.get("view") : "material";

// Mood and sky are laid over what the game has. A link can choose them:
// ?game=landscape&sky=Night&mood=Cold
const chosen = (name, choices) => choices.some(([choice]) => choice === parameters.get(name)) ? parameters.get(name) : "own";
document.documentElement.dataset.mood = chosen("mood", MOODS);
if (game.sky) document.documentElement.dataset.sky = chosen("sky", SKIES);
// See `follow_page_view` in the engine. On, unless the visitor turned it off.
if (game.mouse) {
  document.documentElement.dataset.mouseFix = recall("mouseFix") === "off" ? "off" : "on";
}

// How loud the music and the sounds are, on top of what the game itself has.
// The game reads both from the page, see `page_volumes` in the engine.
const volumes = Object.fromEntries(["music", "sounds"].map((name) => {
  const saved = recall(name);
  return [name, VOLUMES.some(([volume]) => volume === saved) ? saved : "1"];
}));
let muted = recall("muted") === "yes";
const shareVolumes = () => {
  for (const [name, volume] of Object.entries(volumes)) document.documentElement.dataset[name] = muted ? "0" : volume;
};
shareVolumes();

const icon = (name) => {
  const element = Object.assign(document.createElement("span"), { className: "icon" });
  element.style.maskImage = `url("../icons/${name}.svg")`;
  element.setAttribute("aria-hidden", "true");
  return element;
};

// Where a game made of letters has a word instead of an icon.
const inLetters = (...words) => game.ascii ? inWords(...words) : [];

// What a part of the bar says, and what it says where there is less room.
function inWords(long, short = long) {
  if (short === long) return [long];
  return [["long", long], ["short", short]].map(([className, textContent]) => Object.assign(document.createElement("span"), { className, textContent }));
}

// Everything silent and back, next to the settings.
const silence = Object.assign(document.createElement("button"), { id: "mute", type: "button" });
silence.setAttribute("aria-label", "Mute");
function mute(yes) {
  muted = yes;
  remember("muted", yes ? "yes" : "no");
  shareVolumes();
  silence.replaceChildren(icon(yes ? "speaker-x" : "speaker-high"), ...inLetters(yes ? "Sound off" : "Sound on"));
  silence.setAttribute("aria-pressed", String(yes));
  silence.title = yes ? "Turn the sound on" : "Turn the sound off";
}
mute(muted);

// Full screen, without the browser's address bar. Browsers allow that only
// after a touch or a click, so a phone goes there with the first touch, and
// again with the next one after the screen was left. The button ends that for
// good. iPhones let no page do this: there it takes "Add to Home Screen".
const root = document.documentElement;
const fill = root.requestFullscreen ?? root.webkitRequestFullscreen;
const isFull = () => !!(document.fullscreenElement ?? document.webkitFullscreenElement);
const wholeScreen = Object.assign(document.createElement("button"), { id: "full", type: "button" });
let wantsFull = fingers && recall("full") !== "no";
function goFull() {
  // Some browsers answer with a promise. One may refuse: the game goes on.
  if (!isFull()) fill.call(root, { navigationUI: "hide" })?.catch?.(() => {});
}
function showFull() {
  const full = isFull();
  wholeScreen.replaceChildren(icon(full ? "corners-in" : "corners-out"), ...inLetters("Full screen", "Full"));
  wholeScreen.setAttribute("aria-label", "Full screen");
  wholeScreen.setAttribute("aria-pressed", String(full));
  wholeScreen.title = full ? "Leave the full screen" : "Full screen";
}
// Inside the website's page, the page has a button of its own for this.
const canFill = window.top === window && !!fill && (document.fullscreenEnabled ?? document.webkitFullscreenEnabled);
if (canFill) {
  showFull();
  for (const type of ["fullscreenchange", "webkitfullscreenchange"]) document.addEventListener(type, showFull);
  wholeScreen.addEventListener("click", () => {
    wantsFull = !isFull() && fingers;
    if (fingers) remember("full", wantsFull ? "yes" : "no");
    if (isFull()) (document.exitFullscreen ?? document.webkitExitFullscreen).call(document);
    else goFull();
  });
  // Before the game, which may keep the touch to itself. Not on what opens a
  // list or leads away.
  for (const type of ["touchend", "click"]) {
    window.addEventListener(type, (event) => {
      if (wantsFull && !event.target.closest?.("#full, a, select")) goFull();
    }, { capture: true, passive: true });
  }
}

// The window with all settings, folded away behind a button.
function showSettings(canvas) {
  const page = document.documentElement.dataset;
  const settings = Object.assign(document.createElement("section"), { id: "settings" });
  settings.setAttribute("aria-label", "Settings");

  // One setting: an icon, its name, and a list.
  const chooser = (label, picture, about, choices, change) => {
    const choice = Object.assign(document.createElement("label"), { className: "choice", title: about });
    const select = document.createElement("select");
    for (const [name, text] of choices) select.append(new Option(text, name));
    select.addEventListener("change", () => {
      change(select.value);
      // Chosen with the mouse, the keys belong to the game again.
      if (!select.matches(":focus-visible")) canvas?.focus();
    });
    choice.append(icon(picture), Object.assign(document.createElement("span"), { textContent: label }), select);
    return { choice, select };
  };

  // The quality of everything at once.
  const levels = Object.assign(document.createElement("div"), { className: "levels" });
  levels.setAttribute("role", "group");
  levels.setAttribute("aria-label", "Quality of the picture");
  const buttons = QUALITIES.map(([name, text]) => {
    const button = Object.assign(document.createElement("button"), { type: "button" });
    if (name === "auto") button.title = fingers ? "Starts low, and goes up while the game is fast" : "Starts high, and steps down when the game gets slow";
    button.append(...(name === "auto" ? [icon("magic-wand")] : []), text);
    button.addEventListener("click", (event) => {
      page.quality = name;
      own.clear();
      shareParts();
      remember("quality", name);
      remember("qualityParts", "");
      show();
      if (event.detail > 0) canvas?.focus();
    });
    levels.append(button);
    return button;
  });
  const changed = Object.assign(document.createElement("button"), { type: "button", className: "changed", title: "Let every part go with the quality again" });
  changed.append(icon("arrow-counter-clockwise"), "Reset");
  changed.addEventListener("click", (event) => {
    own.clear();
    shareParts();
    remember("qualityParts", "");
    show();
    if (event.detail > 0) canvas?.focus();
  });
  const close = Object.assign(document.createElement("button"), { type: "button", className: "close" });
  close.setAttribute("aria-label", "Close the settings");
  close.append(icon("x"), ...inLetters("x"));
  const head = document.createElement("header");
  const title = Object.assign(document.createElement("h2"), { textContent: "Quality" });
  title.prepend(icon("gauge"));
  head.append(title, levels, changed, close);

  const parts = Object.assign(document.createElement("div"), { className: "choices" });
  const lists = PARTS.map(([name, label, picture, choices, about]) => {
    const { choice, select } = chooser(label, picture, about, choices, (value) => {
      own.set(name, value);
      shareParts();
      remember("qualityParts", [...own].map((part) => part.join("=")).join(";"));
      show();
    });
    parts.append(choice);
    return [name, choice, select];
  });

  // What changes the picture without making it finer. Not remembered: a visit
  // starts with the game as it is meant to be.
  const looks = Object.assign(document.createElement("div"), { className: "choices looks" });
  const look = (label, picture, about, attribute, choices, keep) => {
    const { choice, select } = chooser(label, picture, about, choices, (value) => {
      page[attribute] = value;
      if (keep) remember(attribute, value);
    });
    select.value = page[attribute];
    looks.append(choice);
    return select;
  };
  if (game.style) {
    const style = look("Style", "paint-brush", "How the whole game is drawn", "style", [["stylized", "Stylized"], [game.style, game.style === "pixel art" ? "Pixel art" : "Low poly"]]);
    // The game's own menu can change it too.
    new MutationObserver(() => { style.value = page.style; }).observe(document.documentElement, { attributeFilter: ["data-style"] });
  }
  look("Mood", "palette", "Mood of the picture", "mood", MOODS);
  if (game.sky) look("Sky", "cloud-sun", "Sky and light", "sky", SKIES);
  look("View", "eye", "As it is, in plain gray to see the shapes, or only the edges of the triangles", "view", VIEWS);
  // For games where the mouse turns the view.
  if (game.mouse && !fingers) look("Mouse fix", "mouse", "Leaves out false jumps of the mouse, which browsers report now and then", "mouseFix", FIXES, true);

  const volume = (label, picture, about, name) => {
    const { choice, select } = chooser(label, picture, about, VOLUMES, (value) => {
      volumes[name] = value;
      remember(name, value);
      // Whoever turns it up wants to hear it.
      if (value !== "0") mute(false);
      shareVolumes();
    });
    select.value = volumes[name];
    looks.append(choice);
  };
  volume("Music", "music-notes", "How loud the music is", "music");
  volume("Sounds", "speaker-high", "How loud everything else is", "sounds");

  // The engine says what every part is at, also when it steps down by itself.
  const show = () => {
    const now = readParts(page.qualityNow);
    buttons.forEach((button, index) => {
      const [name] = QUALITIES[index];
      button.setAttribute("aria-pressed", String(name === page.quality));
      button.classList.toggle("now", page.quality === "auto" && name === now.get("level"));
    });
    for (const [name, choice, select] of lists) {
      select.value = own.get(name) ?? now.get(name) ?? "";
      choice.classList.toggle("own", own.has(name));
    }
    changed.hidden = !own.size;
  };
  show();
  new MutationObserver(show).observe(document.documentElement, { attributeFilter: ["data-quality-now"] });
  // The engine notes when the graphics driver refused one of its programs.
  const plainer = Object.assign(document.createElement("p"), { className: "plainer", hidden: true });
  const refused = () => {
    plainer.hidden = !page.refused;
    plainer.textContent = "This device refused a part of the graphics, so the game uses a plainer one.";
    plainer.title = page.refused ?? "";
  };
  refused();
  new MutationObserver(refused).observe(document.documentElement, { attributeFilter: ["data-refused"] });
  settings.append(head, parts, looks, plainer);
  return settings;
}

// Shows what the game costs, twice a second: pictures per second, and what
// the game writes into `data-stats` of the page (draw calls, triangles in
// view, triangles of everything in the scene). Twice a
// second and only when a number changed, so that showing it costs nothing
// that the game would feel.
function showPanel(canvas) {
  const panel = document.createElement("div");
  panel.id = "panel";
  // Inside the website's page, the page lays its own buttons over the lower
  // edge of the game. The panel stands above them.
  // The page's own buttons lie over the game there, unless it keeps them off.
  if (window.top !== window && !parameters.has("clear")) panel.classList.add("inside");
  // These games say in the other corner how they are played.
  if (game.right) panel.classList.add("right");
  // This one has buttons at the upper edge too: fingers find the panel between those below.
  if (game.low) panel.classList.add("low");
  // And this one has buttons of its own on the right half.
  if (game.half) panel.classList.add("half");
  const speed = document.createElement("div");
  speed.id = "speed";
  const parts = ["Pictures per second", "Draw calls: how often the graphics card is told to draw", "Triangles in view, of all triangles in the scene"].map((title) => {
    const part = document.createElement("span");
    part.title = title;
    part.append("");
    speed.append(part);
    return part;
  });
  parts[1].append(...inWords(" draw calls", " draws"));
  parts[2].append(...inWords(" triangles", ""));
  const settings = showSettings(canvas);
  const toggle = Object.assign(document.createElement("button"), { id: "toggle", type: "button" });
  toggle.append(icon("sliders-horizontal"), ...inWords("Settings", game.ascii ? "Settings" : ""));
  toggle.setAttribute("aria-label", "Settings");
  toggle.title = "Settings";
  toggle.setAttribute("aria-controls", "settings");
  const fold = (open) => {
    settings.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
  };
  fold(false);
  toggle.addEventListener("click", (event) => {
    fold(settings.hidden);
    // After a click the keys belong to the game again. Someone who pressed
    // the button with the keyboard goes on to the settings.
    if (event.detail > 0) canvas?.focus();
  });
  settings.querySelector(".close").addEventListener("click", (event) => {
    fold(false);
    (event.detail > 0 ? canvas : toggle)?.focus();
  });
  settings.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    fold(false);
    toggle.focus();
  });
  // The engine listens to every key on the page. What is chosen here with the
  // keyboard must not also steer the game.
  silence.addEventListener("click", (event) => {
    mute(!muted);
    if (event.detail > 0) canvas?.focus();
  });
  for (const part of [settings, toggle, silence, wholeScreen]) {
    for (const type of ["keydown", "keyup"]) part.addEventListener(type, (event) => event.stopPropagation());
  }
  const row = Object.assign(document.createElement("div"), { id: "row" });
  row.append(speed, toggle, silence);
  if (canFill) row.append(wholeScreen);
  // On a page of its own, a way back to the website.
  if (window.top === window) {
    const back = Object.assign(document.createElement("a"), { id: "back", href: "../", title: "Back to the website" });
    back.setAttribute("aria-label", "Website");
    back.append(icon("arrow-left"), ...inWords("Website", game.ascii ? "Back" : ""));
    row.append(back);
  }
  panel.append(settings, row);
  document.body.append(panel);
  // Games leave room for one row. Where it would break into several, it says
  // everything shorter, if that saves a row. Numbers grow while a game runs, so
  // what fits in one row stays as it is until the window changes.
  let wide = 0;
  const fit = () => {
    const now = panel.clientWidth;
    if (now === wide && row.offsetHeight < toggle.offsetHeight * 1.5) return;
    wide = now;
    panel.classList.remove("short");
    const high = row.offsetHeight;
    panel.classList.add("short");
    if (row.offsetHeight >= high) panel.classList.remove("short");
  };
  // The buttons for fingers stand above it, however high it is.
  const watch = new ResizeObserver(() => {
    fit();
    const top = row.getBoundingClientRect().top;
    document.documentElement.style.setProperty("--panel", `${Math.round(innerHeight - top - 12)}px`);
  });
  watch.observe(row);
  watch.observe(panel);
  // Letters are wider or narrower once their font is there.
  document.fonts?.ready.then(() => { wide = 0; fit(); });
  let counted = false;

  const set = (part, text) => {
    if (part.firstChild.data !== text) part.firstChild.data = text;
  };
  let since = performance.now();
  drawn = 0;
  setInterval(() => {
    const now = performance.now();
    set(parts[0], `${Math.round((drawn * 1000) / (now - since))} fps`);
    drawn = 0;
    since = now;
    const [draws, triangles, all] = (document.documentElement.dataset.stats ?? "").split(" ").map(Number);
    if (Number.isFinite(all)) {
      set(parts[1], `${draws}`);
      set(parts[2], `${short(triangles)} of ${short(all)}`);
      if (!counted) wide = 0, fit();
      counted = true;
    }
  }, 500);
}

// Buttons for fingers. They press the same keys a keyboard would, so the
// games need to know nothing about them.
function showTouch(canvas) {
  if (!game.touch || !canvas) return;
  const layer = document.createElement("div");
  layer.id = "touch";
  const key = (code, down) => canvas.dispatchEvent(new KeyboardEvent(down ? "keydown" : "keyup", { code, key: code, bubbles: true, cancelable: true }));
  const held = new Set();
  const hold = (codes) => {
    for (const code of held) if (!codes.includes(code)) { key(code, false); held.delete(code); }
    for (const code of codes) if (!held.has(code)) { key(code, true); held.add(code); }
  };
  const button = (name, label, code) => {
    const element = document.createElement("button");
    element.type = "button";
    element.className = name;
    element.setAttribute("aria-label", label);
    element.append(Object.assign(document.createElement("span"), { className: "icon" }));
    const set = (down) => (event) => {
      event.preventDefault();
      element.classList.toggle("down", down);
      const codes = typeof code === "function" ? code(down) : [code];
      for (const one of codes) key(one, down);
    };
    element.addEventListener("pointerdown", (event) => { element.setPointerCapture(event.pointerId); set(true)(event); });
    for (const type of ["pointerup", "pointercancel"]) element.addEventListener(type, set(false));
    layer.append(element);
  };
  if (game.touch.sides) {
    button("left", "Walk left", "KeyA");
    button("right", "Walk right", "KeyD");
  }
  if (game.touch.stick) {
    // A stick: where the thumb is, seen from its middle, decides the keys.
    const stick = Object.assign(document.createElement("div"), { id: "stick" });
    stick.setAttribute("role", "group");
    stick.setAttribute("aria-label", "Move");
    const knob = document.createElement("i");
    stick.append(knob);
    const move = (event) => {
      const box = stick.getBoundingClientRect();
      const reach = box.width / 2;
      let x = (event.clientX - box.left - reach) / reach;
      let y = (event.clientY - box.top - reach) / reach;
      const far = Math.hypot(x, y);
      if (far > 1) { x /= far; y /= far; }
      knob.style.transform = `translate(${x * reach * 0.6}px, ${y * reach * 0.6}px)`;
      const codes = [];
      if (y < -0.35) codes.push("KeyW");
      if (y > 0.35) codes.push("KeyS");
      if (x < -0.35) codes.push("KeyA");
      if (x > 0.35) codes.push("KeyD");
      hold(codes);
    };
    const rest = () => {
      stick.classList.remove("down");
      knob.style.transform = "";
      hold([]);
    };
    stick.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      stick.setPointerCapture(event.pointerId);
      stick.classList.add("down");
      move(event);
    });
    stick.addEventListener("pointermove", (event) => { if (stick.classList.contains("down")) move(event); });
    for (const type of ["pointerup", "pointercancel"]) stick.addEventListener(type, rest);
    layer.append(stick);
  }
  if (game.touch.jump) button("jump", "Jump", "Space");
  if (game.touch.places) {
    // The landscape has places on the number keys: each press goes to the next.
    let place = 0;
    button("place", "Go to the next place", (down) => {
      if (down) place = (place % game.touch.places) + 1;
      return [`Digit${place % 10}`];
    });
  }
  document.body.append(layer);
}

// The program of a game is a large file, named after its version. The website's
// server gets it from GitHub with each deploy, see website/tools/fetch_games.sh. Should
// it not be there, it comes from GitHub. On the computer of whoever works on the
// website, the file that games.py wrote comes first. `?online` skips that.
async function program() {
  const local = ["localhost", "127.0.0.1"].includes(location.hostname) && !parameters.has("online");
  const file = `${id}/${game.wasm}.wasm`;
  const addresses = [...(local ? [`${id}/game_bg.wasm`] : []), file, `https://sysoutch.github.io/A-Real-Engine-Games/${file}`];
  const problems = [];
  for (const address of addresses) {
    try {
      const response = await fetch(address);
      if (response.ok) return response;
      problems.push(`${address}: ${response.status}`);
    } catch (error) {
      problems.push(`${address}: ${error.message}`);
    }
  }
  throw Object.assign(new Error(problems.join(", ")), { notLoaded: true });
}

// Passes the file on while counting how much of it has arrived.
function counted(response) {
  let loaded = 0;
  const counter = new TransformStream({
    transform(chunk, controller) {
      loaded += chunk.byteLength;
      progress(Math.min(loaded / game.size, 1));
      if (loaded >= game.size) message.textContent = `Starting ${game.name}`;
      controller.enqueue(chunk);
    },
  });
  return new Response(response.body.pipeThrough(counter), {
    headers: { "content-type": "application/wasm" },
  });
}

// After the start, preparing the graphics takes a moment. The engine writes
// `data-drawn` when the graphics card has finished the first picture. Do not
// look into the canvas for it: that makes the whole page wait for the card,
// for many seconds on a phone.
function firstPicture() {
  const page = document.documentElement;
  return new Promise((resolve) => {
    if (page.dataset.drawn) return resolve();
    const seen = new MutationObserver(() => done());
    const tooLong = setTimeout(() => done(), 20000);
    const done = () => {
      seen.disconnect();
      clearTimeout(tooLong);
      resolve();
    };
    seen.observe(page, { attributeFilter: ["data-drawn"] });
  });
}

// How much memory the game holds, once it runs.
let memoryUsed;

// A phone can take the graphics away from a game that asks too much, or the
// game can break. Then the picture stands still for good, so this says why and
// offers to start again with less.
function whenStopped(canvas) {
  const graphics = "The browser took the graphics away, most likely because the game asked for too much.";
  // What the engine said last, and what it ran on, for whoever reports it.
  const details = () => {
    const failed = document.documentElement.dataset.failed?.replace(/\s+/g, " ").trim();
    const memory = Math.round((memoryUsed?.() ?? 0) / 1048576);
    const browser = navigator.userAgent.match(/(Firefox|SamsungBrowser|EdgA?|CriOS|FxiOS|Chrome|Version)\/\d+/)?.[0].replace("/", " ");
    // The device first: a small screen may not show all of it.
    return [browser, document.documentElement.dataset.graphics, failed?.slice(0, 420) ?? (memory && `It used ${memory} MB of memory`)].filter(Boolean).join(" | ");
  };
  const stopped = (reason) => {
    const shown = document.querySelector("#stopped small");
    // A game breaks off when the graphics are gone, and says so first. The
    // graphics are the reason then.
    if (shown && reason === graphics) shown.textContent = reason;
    if (shown) return;
    const box = Object.assign(document.createElement("div"), { id: "stopped" });
    box.setAttribute("role", "alert");
    const again = Object.assign(document.createElement("button"), { type: "button", textContent: "Start again with a lighter picture" });
    again.addEventListener("click", () => {
      // Leaving the page would take the note away.
      window.removeEventListener("pagehide", started);
      remember("starting", id);
      // A quality in the address would win over the note.
      const address = new URL(location.href);
      for (const name of ["quality", "parts"]) address.searchParams.delete(name);
      if (address.href === location.href) location.reload();
      else location.replace(address);
    });
    box.append(
      Object.assign(document.createElement("p"), { textContent: `${game.name} stopped` }),
      Object.assign(document.createElement("small"), { textContent: reason }),
      again,
      Object.assign(document.createElement("code"), { textContent: details() }),
    );
    document.body.append(box);
    again.focus();
  };
  canvas?.addEventListener("webglcontextlost", () => stopped(graphics));
  new MutationObserver(() => stopped(graphics)).observe(document.documentElement, { attributeFilter: ["data-lost"] });
  // No graphics at all: nothing breaks then, and nothing is ever drawn.
  const failed = () => { if (document.documentElement.dataset.failed?.startsWith("no graphics")) stopped("The game got no graphics from this browser. It needs WebGPU or WebGL2."); };
  new MutationObserver(failed).observe(document.documentElement, { attributeFilter: ["data-failed"] });
  failed();
  // Only errors of the game itself, not of an extension of the browser.
  window.addEventListener("error", ({ error, message }) => {
    if (error instanceof WebAssembly.RuntimeError) stopped(document.documentElement.dataset.failed
      ? "Something in the game went wrong."
      : `Something in the game went wrong: ${message.replace(/^(Uncaught )?(\w*Error: )?/, "")}.`);
  });
}

try {
  const [{ default: start }, response] = await Promise.all([
    import(`./${id}/game.js`),
    program(),
  ]);
  const { memory } = await start({ module_or_path: counted(response) });
  memoryUsed = () => memory?.buffer.byteLength ?? 0;
  const canvas = document.querySelector("canvas");
  canvas?.focus();
  whenStopped(canvas);
  await firstPicture();
  // The picture fades away over the game, which already listens.
  const loading = document.getElementById("status");
  loading.classList.add("done");
  setTimeout(() => loading.remove(), 600);
  setTimeout(started, 8000);
  showPanel(canvas);
  // Also on a laptop with a touch screen, once it is touched.
  if (fingers) showTouch(canvas);
  else window.addEventListener("touchstart", () => showTouch(canvas), { once: true, passive: true });
} catch (error) {
  console.error(error);
  started();
  bar.remove();
  letters.remove();
  message.classList.add("failed");
  message.textContent = location.protocol === "file:"
    ? "The game only starts from a web server, not from a file on disk."
    : error.notLoaded
      ? `${game.name} could not be loaded. Check the connection and load the page again.`
      : `${game.name} could not start in this browser. It needs WebGPU or WebGL2.`;
}
