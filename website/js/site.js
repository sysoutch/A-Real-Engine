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

for (const stage of document.querySelectorAll(".stage")) {
  const button = stage.querySelector("[data-start]");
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
    if (stage.classList.contains("playing")) {
      stage.querySelector("iframe").focus();
      return;
    }
    stop();

    const { game, title } = stage.dataset;
    const frame = make("iframe", { src: `play/index.html?game=${game}${styles ? `&style=${encodeURIComponent(styles.chosen)}` : ""}${screen === stage ? "" : "&clear"}`, title, allow: "fullscreen; gamepad; autoplay" });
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
  box.prepend(list);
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
  const what = line ? "the clip" : "the clips";
  const toggle = iconButton("pause", `Pause ${what}`);
  toggle.className = "toggle";
  toggle.addEventListener("click", () => {
    paused = !paused;
    toggle.replaceChildren(...iconButton(paused ? "play" : "pause", `${paused ? "Play" : "Pause"} ${what}`).childNodes);
    update();
  });
  if (line) line.append(toggle);
  else list.before(toggle);
}

// The logo is a gem whose colors all come from one hue. A visitor's choice is
// kept on their computer.
const setHue = (hue) => {
  document.documentElement.style.setProperty("--gem-hue", hue);
  // The page icon is a file of its own, so it gets the hue written in.
  const drawn = document.querySelector(".name .gem");
  const icon = document.querySelector('link[rel="icon"][type="image/svg+xml"]');
  if (!drawn || !icon) return;
  const copy = drawn.cloneNode(true);
  copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  const text = copy.outerHTML.replace(/var\(--gem-hue, \d+\)/g, hue);
  icon.href = `data:image/svg+xml,${encodeURIComponent(text)}`;
};
let kept = null;
try { kept = localStorage.getItem("gem"); } catch { /* private windows may refuse */ }
if (kept !== null && /^\d{1,3}$/.test(kept)) setHue(kept);

// A small game in the foot of the page: eight gems to collect. Each has its
// own color, and the logo takes the color of the one picked up last. Without
// this file there is only the sentence.
const GEMS = [
  [44, "gold"], [355, "red"], [22, "orange"], [140, "green"],
  [176, "teal"], [212, "blue"], [265, "purple"], [322, "pink"],
];
const said = [
  "Eight gems are lying around down here. Pick one up and the logo takes its color.",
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
  const drawn = document.querySelector(".name .gem");
  if (!drawn) continue;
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
      gem.append(drawn.cloneNode(true));
      gem.addEventListener("click", () => {
        gem.classList.add("taken");
        gem.disabled = true;
        left -= 1;
        setHue(hue);
        try { localStorage.setItem("gem", hue); } catch { /* then it lasts until the page closes */ }
        if (left > 0) {
          const line = said[GEMS.length - left];
          text.textContent = line.replace("{color}", color).replace("{Color}", color[0].toUpperCase() + color.slice(1));
          // The next gem gets the focus, so the keyboard can go on.
          row.querySelector("button:not(.taken)")?.focus({ preventScroll: true });
          return;
        }
        text.replaceChildren(`All eight, and the logo stays ${color}. `, make("a", { href: `${pocket.dataset.gems}play/?game=coin_rush`, textContent: "The real game has a hero and a red ball." }));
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
