// The page works without this file: the play buttons are links to play/, and
// both languages of the script are shown one below the other.

const make = (tag, properties) => Object.assign(document.createElement(tag), properties);

// A button with an icon from css/site.css in front of its text.
function iconButton(icon, text) {
  const button = make("button", { type: "button" });
  const picture = make("span", { className: `icon ${icon}` });
  picture.setAttribute("aria-hidden", "true");
  button.append(picture, text);
  return button;
}

// Games that can be drawn in two styles get a switch. It changes the picture
// before the game starts, and the game itself while it runs. The game keeps
// the style in the attribute `data-style` of its page, so that a choice in its
// own menu shows up here too.
// The second style of a game stands in `data-other-style` of its picture.
const STYLIZED = ["stylized", "Stylized", "plant"];
const OTHER_STYLES = { "low poly": ["low poly", "Low poly", "polygon"], "pixel art": ["pixel art", "Pixel art", "pixels"] };

function styleSwitch(stage) {
  const row = make("div", { className: "styles", role: "group" });
  row.setAttribute("aria-label", `Style of ${stage.dataset.title}`);
  const other = stage.querySelector("[data-other-style]");
  const styles = [STYLIZED, OTHER_STYLES[other.dataset.otherStyle]];
  let chosen = STYLIZED[0];
  let page = null;
  let watcher = null;
  const load = () => {
    for (const part of other.querySelectorAll("[data-src], [data-srcset]")) {
      if (part.dataset.srcset) part.srcset = part.dataset.srcset;
      if (part.dataset.src) part.src = part.dataset.src;
      part.removeAttribute("data-srcset");
      part.removeAttribute("data-src");
    }
  };
  const show = (style) => {
    chosen = style;
    if (style !== STYLIZED[0]) load();
    stage.classList.toggle("other-style", style !== STYLIZED[0]);
    buttons.forEach((button, index) => button.setAttribute("aria-pressed", String(styles[index][0] === style)));
  };
  const buttons = styles.map(([style, label, icon]) => {
    const button = iconButton(icon, label);
    button.addEventListener("click", () => {
      show(style);
      if (page) page.dataset.style = style;
    });
    return button;
  });
  row.append(...buttons);
  // The second picture is only fetched by those who are about to look at it.
  for (const type of ["pointerenter", "focusin"]) row.addEventListener(type, load, { once: true });
  show(chosen);
  return {
    row,
    get chosen() { return chosen; },
    follow(frame) {
      frame.addEventListener("load", () => {
        page = frame.contentDocument?.documentElement ?? null;
        if (!page) return;
        page.dataset.style = chosen;
        watcher = new MutationObserver(() => {
          const now = page?.dataset.style;
          if (now !== chosen && styles.some(([style]) => style === now)) show(now);
        });
        watcher.observe(page, { attributeFilter: ["data-style"] });
      });
    },
    leave() {
      watcher?.disconnect();
      page = watcher = null;
    },
  };
}

// Starts a game in the place of its picture. Only one runs at a time.
let stop = () => {};

for (const stage of document.querySelectorAll(".stage")) for (const button of stage.querySelectorAll("[data-start]")) {
  // Where the game goes: a box of its own, or the whole part of the page.
  const screen = stage.querySelector("[data-screen]") ?? stage;
  const styles = stage.querySelector("[data-other-style]") ? styleSwitch(stage) : null;
  const place = make("div", { className: "styles-place" });
  if (styles) {
    place.append(styles.row);
    button.closest(".actions").after(place);
  }
  button.addEventListener("click", (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    // A phone has no room for a game inside the page: there the link opens
    // the game on a page of its own, with buttons for fingers.
    if (matchMedia("(hover: none) and (pointer: coarse)").matches) return;
    event.preventDefault();
    // What a button leaves out is the same for its whole part of the page.
    const { game, title, with: more } = { ...stage.dataset, ...button.dataset };
    if (stage.classList.contains("playing") && stage.dataset.now === game) {
      stage.querySelector("iframe").focus();
      return;
    }
    stop();

    stage.dataset.now = game;
    const frame = make("iframe", { src: `play/index.html?game=${game}${styles ? `&style=${encodeURIComponent(styles.chosen)}` : ""}${more ? `&${more}` : ""}${screen === stage && !stage.matches(".opening") ? "" : "&clear"}`, title, allow: "fullscreen; gamepad; autoplay" });
    const bar = make("div", { className: "playbar" });
    const end = iconButton("stop", `Stop ${title}`);
    const full = iconButton("full", "Full screen");
    bar.append(end);
    if (document.fullscreenEnabled) bar.append(full);
    if (styles) {
      bar.append(styles.row);
      styles.follow(frame);
    }

    stop = () => {
      if (styles) {
        styles.leave();
        place.append(styles.row);
      }
      frame.remove();
      bar.remove();
      stage.classList.remove("playing");
      stop = () => {};
    };
    end.addEventListener("click", () => {
      stop();
      button.focus({ preventScroll: true });
    });
    full.addEventListener("click", async () => {
      // A browser may refuse. The game then goes on in the page.
      await frame.requestFullscreen().catch(() => {});
      frame.focus();
    });

    stage.classList.add("playing");
    screen.append(frame, bar);
    frame.focus({ preventScroll: true });
    // The game may be larger than what is left of the window below its button.
    if (screen !== stage) {
      const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
      screen.scrollIntoView({ block: "nearest", behavior: calm ? "auto" : "smooth" });
    }
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    screen.scrollIntoView({ block: "center", behavior: calm ? "auto" : "smooth" });
  });
}

// Shows one language at a time.
// A button that copies the code that `find` gives.
function copier(find) {
  const button = make("button", { type: "button", className: "copy" });
  const icon = make("span", { className: "icon copy-sign" });
  const word = make("span", { className: "word", textContent: "Copy" });
  button.setAttribute("aria-label", "Copy the code");
  icon.setAttribute("aria-hidden", "true");
  word.setAttribute("role", "status");
  button.append(icon, word);
  let timer;
  button.addEventListener("click", async () => {
    const code = find();
    let copied = true;
    try {
      await navigator.clipboard.writeText(`${code.textContent}\n`);
    } catch {
      // The browser does not allow it. Then the code is at least selected.
      copied = false;
      getSelection().selectAllChildren(code);
    }
    button.classList.toggle("done", copied);
    icon.className = `icon ${copied ? "check" : "copy-sign"}`;
    word.textContent = copied ? "Copied" : "Selected";
    button.setAttribute("aria-label", copied ? "Copied" : "Selected, copy it with your keyboard");
    clearTimeout(timer);
    timer = setTimeout(() => {
      button.classList.remove("done");
      icon.className = "icon copy-sign";
      word.textContent = "Copy";
      button.setAttribute("aria-label", "Copy the code");
    }, 2000);
  });
  return button;
}
for (const listing of document.querySelectorAll(".listing")) {
  listing.querySelector(".code-head").append(copier(() => listing.querySelector("pre")));
}

for (const box of document.querySelectorAll("[data-tabs]")) {
  const panels = [...box.querySelectorAll("[data-tab]")];
  const list = make("div", { className: "tabs", role: "tablist" });
  list.setAttribute("aria-label", "Language");
  const tabs = panels.map((panel, index) => {
    const tab = make("button", { type: "button", role: "tab", id: `tab-${index}`, textContent: panel.dataset.tab });
    panel.id = `panel-${index}`;
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    tab.setAttribute("aria-controls", panel.id);
    tab.addEventListener("click", () => show(index));
    return tab;
  });
  function show(chosen) {
    tabs.forEach((tab, index) => {
      tab.setAttribute("aria-selected", String(index === chosen));
      tab.tabIndex = index === chosen ? 0 : -1;
      panels[index].hidden = index !== chosen;
    });
  }
  list.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = (tabs.indexOf(document.activeElement) + step + tabs.length) % tabs.length;
    show(next);
    tabs[next].focus();
  });
  list.append(...tabs);
  const head = make("div", { className: "code-head" });
  head.append(list, copier(() => panels.find((panel) => !panel.hidden).querySelector("pre")));
  box.prepend(head);
  box.classList.add("tabbed");
  show(0);
}

// Clips play without sound while they are on screen, and one button stops
// them all. Whoever asked for less motion gets the usual controls instead, as
// does a browser without this file.
for (const list of document.querySelectorAll("[data-clips]")) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches || !("IntersectionObserver" in window)) continue;
  const clips = [...list.querySelectorAll("video")];
  const seen = new Set();
  let paused = false;
  const update = () => {
    for (const clip of clips) {
      // A browser may refuse to start a film. Its picture stays then.
      if (!paused && seen.has(clip)) clip.play().catch(() => {});
      else clip.pause();
    }
  };
  const watcher = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) seen.add(entry.target);
      else seen.delete(entry.target);
    }
    update();
  }, { threshold: 0.4 });
  for (const clip of clips) {
    clip.controls = false;
    watcher.observe(clip);
  }
  // A clip in a guide has the button in the line below it.
  const line = list.querySelector(":scope > figcaption");
  const what = clips.length === 1 ? "the clip" : "the clips";
  const toggle = iconButton("pause", `Pause ${what}`);
  toggle.className = "toggle";
  toggle.addEventListener("click", () => {
    paused = !paused;
    toggle.replaceChildren(...iconButton(paused ? "play" : "pause", `${paused ? "Play" : "Pause"} ${what}`).childNodes);
    update();
  });
  // One beside a text has it below that text.
  const beside = list.querySelector(":scope > .text");
  if (line ?? beside) (line ?? beside).append(toggle);
  else list.before(toggle);
}

// The songs of the games. One plays at a time, and it stops when a game starts,
// which brings music of its own.
for (const list of document.querySelectorAll("[data-songs]")) {
  const sound = new Audio();
  sound.preload = "none";
  sound.loop = true;
  let current = null;
  const time = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
  const rows = [...list.children].map((row) => {
    const name = row.querySelector(".song").textContent;
    const button = iconButton("play", "");
    const length = row.querySelector(".length");
    const usual = length.textContent;
    const bars = make("span", { className: "bars" });
    bars.setAttribute("aria-hidden", "true");
    bars.append(...Array.from({ length: 4 }, () => make("i", {})));
    row.prepend(button);
    const show = () => {
      const plays = current === row && !sound.paused;
      button.firstChild.className = `icon ${plays ? "pause" : "play"}`;
      // Bars that jump, beside the song that plays.
      if (plays !== bars.isConnected) plays ? row.querySelector(".song").append(bars) : bars.remove();
      button.setAttribute("aria-label", `${plays ? "Pause" : "Play"} the song of ${name}`);
      const heard = current === row && sound.duration ? sound.currentTime / sound.duration : 0;
      row.style.setProperty("--heard", heard);
      length.textContent = heard ? `${time(sound.currentTime)} of ${usual}` : usual;
    };
    button.addEventListener("click", () => {
      if (current === row && !sound.paused) return sound.pause();
      if (current !== row) {
        current = row;
        sound.src = `${list.dataset.songs}${row.dataset.song}.mp3`;
      }
      sound.play().catch(() => {
        if (current === row && sound.error) length.textContent = "Could not load";
      });
    });
    show();
    return show;
  });
  for (const type of ["play", "pause", "timeupdate", "emptied"]) sound.addEventListener(type, () => rows.forEach((show) => show()));
  for (const start of document.querySelectorAll("[data-start]")) start.addEventListener("click", () => sound.pause());
}

// The logo is a gem whose colors all come from one hue. A click on it opens a
// small menu: another color, and the gem as a picture or in letters. The choice
// is kept on the visitor's computer.
const GEMS = [
  [44, "gold"], [355, "red"], [22, "orange"], [140, "green"],
  [176, "teal"], [212, "blue"], [265, "purple"], [322, "pink"],
];
const remember = (name, value) => {
  try { localStorage.setItem(name, value); } catch { /* then it lasts until the page closes */ }
};
const recall = (name) => {
  try { return localStorage.getItem(name); } catch { return null; /* private windows may refuse */ }
};

// The gem in letters, and the face of the gem that each letter lies on. Written
// by tools/update.mjs from the shape in tools/gem.mjs, as for the editor.
const SMALL_GEM = [
  ["  S###?* ", "  000011 "],
  ["?%##SSS? ", "22334441 "],
  [" ?*#***  ", " 353566  "],
  ["   +**   ", "   556   "],
];
const LARGE_GEM = [
  ["        OKKXNNNN0x       ", "        0000000000       "],
  ["     kNNNNNNNNNNNNkkxd   ", "     00000000000001111   "],
  ["   OMNNNNNNNNNNNNkkkkkkkd", "   2200000000000011111111"],
  [" kMMMMNNNNNNN000000kkkkk ", " 22222000000044444411111 "],
  ["KMMMMKKKKKKK00000000kkko ", "222223333333444444441111 "],
  [" MMMKKKKKKKK0000000000d  ", " 2223333333344444444441  "],
  ["  MKKKKKKKKK000000oooc   ", "  23333333334444446666   "],
  ["   oxxxxxxxK0oooooooc    ", "   555555553466666666    "],
  ["      dxxxxxxooooooc     ", "      55555556666666     "],
  ["        odxxxxooooc      ", "        55555566666      "],
  ["           oxxxooc       ", "           5555666       "],
  ["              doc        ", "              566        "],
];

// As a picture of real letters: they stay sharp at every size, and small ones
// are not made larger by a browser that has a least size for text. Each letter
// has the color of the face below it.
function letterGem(rows, drawn) {
  // Thin letters look darker than faces, so they are lighter. The attribute has
  // the color as it was written: `style.fill` may have it reworded.
  const faces = [...drawn.querySelectorAll("polygon")].map((face) =>
    face.getAttribute("style").match(/fill:([^;]+)/)[1].replace(/(\d+)%\)$/, (_, light) => `${Math.min(90, light * 1.25)}%)`));
  const draw = (tag, attributes) => {
    const element = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
    return element;
  };
  const [wide, high] = [rows[0][0].length * 6, rows.length * 12];
  const side = Math.max(wide, high);
  const picture = draw("svg", { class: "gem-letters", viewBox: `${(wide - side) / 2} ${(high - side) / 2} ${side} ${side}`, "aria-hidden": "true" });
  rows.forEach(([letters, on], row) => {
    [...letters].forEach((letter, column) => {
      if (letter === " ") return;
      const text = draw("text", { x: column * 6 + 3, y: row * 12 + 9.5 });
      text.style.fill = faces[Number(on[column])];
      text.textContent = letter;
      picture.append(text);
    });
  });
  return picture;
}

// Both kinds of the gem on top of each other. The page's attribute `data-logo`
// says which one shows.
function gemBox(drawn, rows) {
  const box = make("span", { className: "gem-box" });
  box.append(drawn.cloneNode(true), letterGem(rows, drawn));
  return box;
}

const firstGem = document.querySelector(".gem")?.cloneNode(true);
const setHue = (hue) => {
  document.documentElement.style.setProperty("--gem-hue", hue);
  // The page icon is a file of its own, so it gets the hue written in.
  const icon = document.querySelector('link[rel="icon"][type="image/svg+xml"]');
  if (firstGem && icon) {
    const copy = firstGem.cloneNode(true);
    copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    icon.href = `data:image/svg+xml,${encodeURIComponent(copy.outerHTML.replace(/var\(--gem-hue, \d+\)/g, hue))}`;
  }
  document.dispatchEvent(new CustomEvent("gem", { detail: Number(hue) }));
};
const setLetters = (on) => { document.documentElement.dataset.logo = on ? "ascii" : "image"; };
const kept = recall("gem");
const hueNow = () => Number(document.documentElement.style.getPropertyValue("--gem-hue") || 44);
if (kept !== null && /^\d{1,3}$/.test(kept)) setHue(kept);
setLetters(recall("logo") === "ascii");

function logoMenu() {
  const menu = make("div", { className: "logo-menu", id: "logo-menu", popover: "auto" });
  menu.setAttribute("role", "dialog");
  menu.setAttribute("aria-label", "Change the logo");
  const choose = (hue) => { setHue(hue); remember("gem", hue); };

  const kinds = make("div", { className: "styles", role: "group" });
  kinds.setAttribute("aria-label", "How the logo is drawn");
  const isLetters = () => document.documentElement.dataset.logo === "ascii";
  const buttons = [["image", "Image", false], ["letters", "ASCII", true]].map(([icon, label, letters]) => {
    const button = iconButton(icon, label);
    button.addEventListener("click", () => {
      setLetters(letters);
      remember("logo", letters ? "ascii" : "image");
      show();
    });
    return [button, letters];
  });
  kinds.append(...buttons.map(([button]) => button));

  const colors = make("div", { className: "logo-colors", role: "group" });
  colors.setAttribute("aria-label", "Color of the logo");
  const gems = GEMS.map(([hue, color]) => {
    const button = make("button", { type: "button", title: color[0].toUpperCase() + color.slice(1) });
    button.setAttribute("aria-label", color);
    button.style.setProperty("--gem-hue", hue);
    button.append(gemBox(firstGem, SMALL_GEM));
    button.addEventListener("click", () => choose(hue));
    return [button, hue];
  });
  colors.append(...gems.map(([button]) => button));

  const any = make("label", { className: "logo-hue", textContent: "Any color" });
  const slider = make("input", { type: "range", min: 0, max: 359, step: 1 });
  slider.addEventListener("input", () => choose(slider.value));
  any.append(slider);

  const show = () => {
    const hue = hueNow();
    for (const [button, letters] of buttons) button.setAttribute("aria-pressed", String(letters === isLetters()));
    for (const [button, own] of gems) button.setAttribute("aria-pressed", String(own === hue));
    slider.value = hue;
  };
  document.addEventListener("gem", show);
  show();
  menu.append(gemBox(firstGem, LARGE_GEM), kinds, colors, any);
  document.body.append(menu);
  return menu;
}

// Below its button, or above it where there is no room, and never outside of
// the window.
function placeMenu(menu, button) {
  const at = button.getBoundingClientRect();
  const { offsetWidth: wide, offsetHeight: high } = menu;
  const below = at.bottom + 8;
  const top = below + high > innerHeight && at.top - 8 - high >= 0 ? at.top - 8 - high : below;
  menu.style.left = `${Math.max(8, Math.min(at.left, innerWidth - wide - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(top, innerHeight - high - 8))}px`;
}

// The gem becomes a button. The name beside it still leads to the first page.
if (firstGem && "popover" in HTMLElement.prototype) {
  const menu = logoMenu();
  let opener = null;
  for (const name of document.querySelectorAll(".name:has(> .gem)")) {
    const button = make("button", { className: "gem-button", type: "button", title: "Change the logo" });
    button.setAttribute("aria-label", "Change the logo");
    button.setAttribute("aria-haspopup", "dialog");
    button.setAttribute("aria-expanded", "false");
    button.append(gemBox(firstGem, SMALL_GEM));
    button.popoverTargetElement = menu;
    button.addEventListener("click", () => { opener = button; }, { capture: true });
    name.querySelector(".gem").remove();
    if (name.matches("a")) {
      const brand = make("div", { className: "brand" });
      name.replaceWith(brand);
      brand.append(button, name);
    } else {
      name.prepend(button);
    }
  }
  const follow = () => { if (opener) placeMenu(menu, opener); };
  menu.addEventListener("toggle", (event) => {
    const open = event.newState === "open";
    opener?.setAttribute("aria-expanded", String(open));
    for (const type of ["scroll", "resize"]) window[open ? "addEventListener" : "removeEventListener"](type, follow, { passive: true });
    if (open) follow();
  });
}

// A small game in the foot of the page: eight gems to collect. Each has its
// own color, and the logo takes the color of the one picked up last. Without
// this file there is only the sentence.
const said = [
  "Gems are lying around down here. Pick one up and the logo takes its color.",
  "Seven left. The logo is {color} now.",
  "Six left. Now it is {color}.",
  "Five left. {Color}. This is going well.",
  "Four left. Halfway there, and {color}.",
  "Three left. {Color} suits it.",
  "Two left. No pressure.",
  "One left. It knows.",
];
for (const pocket of document.querySelectorAll("[data-gems]")) {
  const text = pocket.querySelector(".pocket-text");
  if (!firstGem) continue;
  const row = make("div", { className: "gems" });
  const again = iconButton("play", "Drop them again");
  again.className = "toggle";
  let left = GEMS.length;
  const start = () => {
    left = GEMS.length;
    text.textContent = said[0];
    again.hidden = true;
    row.replaceChildren(...GEMS.map(([hue, color]) => {
      const gem = make("button", { type: "button" });
      gem.setAttribute("aria-label", `Pick up the ${color} gem`);
      gem.style.setProperty("--gem-hue", hue);
      gem.append(gemBox(firstGem, SMALL_GEM));
      gem.addEventListener("click", () => {
        gem.classList.add("taken");
        gem.disabled = true;
        left -= 1;
        setHue(hue);
        remember("gem", hue);
        if (left > 0) {
          const line = said[GEMS.length - left];
          text.textContent = line.replace("{color}", color).replace("{Color}", color[0].toUpperCase() + color.slice(1));
          // The next gem gets the focus, so the keyboard can go on.
          row.querySelector("button:not(.taken)")?.focus({ preventScroll: true });
          return;
        }
        text.replaceChildren(`All eight, and the logo stays ${color}. `, make("a", { href: `${pocket.dataset.gems}play/glyph_mine/`, textContent: "Glyph Mine has more of them, in the dark." }));
        again.hidden = false;
        again.focus({ preventScroll: true });
      });
      return gem;
    }));
  };
  again.addEventListener("click", start);
  pocket.append(row, again);
  start();
}

// A download button leads to the setup that was the newest when this page was
// written. A click asks GitHub whether there is a newer one by now.
document.addEventListener("click", async (event) => {
  const link = event.target.closest("a[data-setup]");
  if (!link || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  let address = link.href;
  try {
    const answer = await fetch("https://api.github.com/repos/sysoutch/A-Real-Engine/releases/latest", { signal: AbortSignal.timeout(3000) });
    const { assets } = await answer.json();
    const setup = assets.find(({ name }) => /^a-real-engine-[\d.]+-setup\.exe$/.test(name));
    if (setup?.browser_download_url.startsWith("https://github.com/sysoutch/A-Real-Engine/releases/download/")) address = setup.browser_download_url;
  } catch { /* The known one is good enough. */ }
  location.assign(address);
});
