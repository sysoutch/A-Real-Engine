// What moves on the website. Every page works and shows everything without this
// file. Whoever asked their computer for less motion gets the pictures at the
// top to click through, and nothing that moves by itself.
{
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const front = document.body.classList.contains("front");
const element = (tag, properties = {}, ...children) => {
  const made = Object.assign(document.createElement(tag), properties);
  made.append(...children);
  return made;
};
const icon = (name) => {
  const made = element("span", { className: `icon ${name}` });
  made.setAttribute("aria-hidden", "true");
  return made;
};

// The pictures at the top, one after the other. The line below the present one
// fills up, and when it is full the next one comes. So whatever stops that line
// stops the change too: the button, another tab, or the page moving on.
for (const show of document.querySelectorAll("[data-slides]")) {
  const slides = [...show.querySelectorAll(".slide")];
  const load = (slide) => {
    for (const part of slide.querySelectorAll("[data-srcset], [data-src]")) {
      if (part.dataset.srcset) part.srcset = part.dataset.srcset;
      if (part.dataset.src) part.src = part.dataset.src;
      part.removeAttribute("data-srcset");
      part.removeAttribute("data-src");
    }
    return slide.querySelector("img").decode().catch(() => {});
  };
  let now = 0;
  let wanted = 0;

  // It names the game in the picture, and the button beside it plays that game.
  const name = element("span", { className: "slide-name" }, element("span"));
  const play = show.querySelector("[data-start]");
  const there = { game: show.dataset.game, with: "", title: show.dataset.title };
  const steps = element("div", { className: "slide-steps", role: "group" });
  steps.setAttribute("aria-label", "Pictures from the engine");
  const buttons = slides.map((slide, index) => {
    const button = element("button", { type: "button", className: "slide-step", title: slide.dataset.name }, element("span", {}, element("i")));
    button.setAttribute("aria-label", `Show: ${slide.dataset.name}`);
    button.addEventListener("click", () => go(index));
    return button;
  });
  steps.append(...buttons);

  async function go(index) {
    wanted = index;
    await load(slides[index]);
    // Someone may have chosen another one while this one was loading.
    if (wanted !== index || (index === now && buttons[index].hasAttribute("aria-current"))) return;
    slides.forEach((slide, other) => {
      // The one that fades out keeps moving until it is gone.
      slide.classList.toggle("leaving", other === now && other !== index);
      slide.classList.toggle("shown", other === index);
      slide.setAttribute("aria-hidden", String(other !== index));
      buttons[other].toggleAttribute("aria-current", other === index);
    });
    now = index;
    const { name: what, game, with: more = "" } = slides[index].dataset;
    name.firstChild.textContent = what;
    // A game that is not on the website for now leaves the button to one that is.
    const { away } = slides[index].dataset;
    const plays = away === undefined ? { game, with: more, title: what.split(",")[0] } : there;
    Object.assign(show.dataset, plays);
    play.href = `play/${plays.game}/${plays.with && `?${plays.with}`}`;
    play.lastElementChild.textContent = away === undefined ? "Play this in the browser" : `Play ${plays.title}`;
    name.classList.remove("fresh");
    void name.offsetWidth;
    name.classList.add("fresh");
    show.dispatchEvent(new CustomEvent("slide", { detail: index }));
    // The next one is ready before its turn.
    load(slides[(index + 1) % slides.length]);
  }
  steps.addEventListener("animationend", () => go((now + 1) % slides.length));

  const bar = element("div", { className: "slide-bar" }, name, steps);
  if (!calm.matches) {
    const pause = element("button", { type: "button", className: "slide-pause" }, icon("pause"));
    const say = () => {
      const paused = show.classList.contains("paused");
      pause.firstChild.className = `icon ${paused ? "play" : "pause"}`;
      pause.setAttribute("aria-label", paused ? "Go on with the pictures" : "Stop the pictures");
    };
    pause.addEventListener("click", () => { show.classList.toggle("paused"); say(); });
    say();
    bar.append(pause);
  }
  play.before(bar);
  bar.append(play);

  // A finger can push them on.
  let from = null;
  show.addEventListener("touchstart", (event) => { from = event.touches.length === 1 ? event.touches[0] : null; }, { passive: true });
  show.addEventListener("touchend", (event) => {
    if (!from) return;
    const [end] = event.changedTouches;
    const [wide, high] = [end.clientX - from.clientX, end.clientY - from.clientY];
    from = null;
    if (Math.abs(wide) > 48 && Math.abs(wide) > 2 * Math.abs(high)) go((now + (wide < 0 ? 1 : slides.length - 1)) % slides.length);
  }, { passive: true });
  go(0);
}

// The bar at the top is clear as long as the page is at its beginning.
const head = document.querySelector(".top");
if (front && head) {
  const look = () => head.classList.toggle("at-rest", scrollY < 40);
  addEventListener("scroll", look, { passive: true });
  look();
}

// It gets dark over the dark parts of a page. Only the line in the middle of
// the bar counts, so the watcher needs to know how high the window is.
if (head && "IntersectionObserver" in window) {
  const parts = document.querySelectorAll(".opening, .dig, .editor, .assistant, .mine, .night, .why, .lost, body > footer");
  let watcher;
  const watch = () => {
    watcher?.disconnect();
    const dark = new Set();
    watcher = new IntersectionObserver((entries) => {
      for (const { target, isIntersecting } of entries) dark[isIntersecting ? "add" : "delete"](target);
      head.classList.toggle("on-dark", dark.size > 0);
    }, { rootMargin: `-38px 0px ${39 - innerHeight}px 0px` });
    for (const part of parts) watcher.observe(part);
  };
  addEventListener("resize", watch, { passive: true });
  watch();
}

// On a phone the links of the bar are in a menu.
const links = head?.querySelector("nav");
if (links && "popover" in HTMLElement.prototype) {
  const menu = element("nav", { className: "site-menu", id: "site-menu", popover: "auto" });
  menu.setAttribute("aria-label", "Menu");
  menu.append(...[...links.children].map((link) => link.cloneNode(true)));
  menu.addEventListener("click", (event) => { if (event.target.closest("a")) menu.hidePopover(); });
  const button = element("button", { type: "button", className: "menu-button" }, icon("menu"));
  button.setAttribute("aria-label", "Menu");
  button.popoverTargetElement = menu;
  menu.addEventListener("toggle", (event) => { button.firstChild.className = `icon ${event.newState === "open" ? "close" : "menu"}`; });
  head.append(button);
  document.body.append(menu);
}

// The link of the part that is in the middle of the window is underlined.
if (front && links) {
  const parts = new Map([...links.children].map((link) => [link.hash && document.querySelector(link.hash), link]));
  parts.delete("");
  parts.delete(null);
  const watcher = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) parts.get(target).classList.toggle("now", isIntersecting);
  }, { rootMargin: "-50% 0px -50% 0px" });
  for (const part of parts.keys()) watcher.observe(part);
}

// What comes in when it reaches the window and fades out when it leaves it, and
// from where. The later ones of a row wait a moment for the first.
const MOVING = {
  up: ".intro > :not(h2), .text > :not(h2), .rush-text > :not(h2), .mine-text > :not(h2), .levels > li, .facts > *, .terms > *, .figures > li, .reasons > li, .planned > *, .status h2 + .text, .status > .wide > h2 ~ p, .more, .pocket, .end > *",
  zoom: ".clips > li, .bento > *, .made > *, .physics .split > img, .split > .clip, .models > .zoom, .screen, .fly-text",
  left: ".request, .then, .calls > li, .status tbody tr",
  right: ".result, .split > .code, .songs > li, .steps > li",
  fade: ".effects",
};
function moveIn() {
  const parts = new Set();
  for (const [from, which] of Object.entries(MOVING)) {
    for (const part of document.querySelectorAll(which)) {
      if (parts.has(part)) continue;
      part.dataset.in = from;
      parts.add(part);
    }
  }
  for (const heading of document.querySelectorAll("#main h2")) {
    const words = heading.textContent.trim().split(/\s+/);
    heading.replaceChildren(...words.flatMap((word, index) => {
      const part = element("span", { textContent: word });
      part.style.setProperty("--n", index);
      return index ? [" ", part] : [part];
    }));
    heading.classList.add("words");
    parts.add(heading);
  }
  const watcher = new IntersectionObserver((entries) => {
    let later = 0;
    for (const { target, isIntersecting, boundingClientRect: box, rootBounds } of entries) {
      if (isIntersecting === target.classList.contains("seen")) continue;
      if (isIntersecting && target.dataset.in) {
        target.style.transitionDelay = `${Math.min(later++, 6) * 70}ms`;
        // Without this, it would also wait before it answers to the mouse.
        setTimeout(() => { target.style.transitionDelay = ""; }, 1400);
      }
      target.classList.toggle("seen", isIntersecting);
      target.classList.toggle("past", !isIntersecting && box.bottom < (rootBounds?.height ?? innerHeight) / 2);
    }
  }, { rootMargin: "-5% 0px -7% 0px" });
  for (const part of parts) watcher.observe(part);
}

// Pictures, tables and code of a guide, and the cards of all guides.
function moveGuide() {
  const watcher = new IntersectionObserver((entries) => {
    let later = 0;
    for (const { target, isIntersecting, boundingClientRect: box } of entries) {
      // What a jump down the page left behind is there when someone comes back.
      if (!isIntersecting && box.top > 0) continue;
      target.style.transitionDelay = `${Math.min(later++, 6) * 60}ms`;
      setTimeout(() => { target.style.transitionDelay = ""; }, 1300);
      target.classList.add("seen");
      watcher.unobserve(target);
    }
  }, { rootMargin: "0px 0px -6% 0px" });
  for (const part of document.querySelectorAll(".docs article > :is(figure, .table, .listing), .guides > li")) {
    part.dataset.in = "up";
    watcher.observe(part);
  }
}

// Whatever runs without end rests while nobody can see it.
const resting = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    target.classList.toggle("away", !isIntersecting);
    target.dispatchEvent(new CustomEvent("away", { detail: !isIntersecting }));
  }
});

// A light follows the mouse over the cards, also over those next to it.
function lightCards() {
  if (!matchMedia("(hover: hover)").matches) return;
  for (const group of document.querySelectorAll(".facts, .bento, .terms, .reasons, .planned")) {
    group.addEventListener("pointermove", (event) => {
      for (const card of group.children) {
        const box = card.getBoundingClientRect();
        card.style.setProperty("--mx", `${event.clientX - box.left}px`);
        card.style.setProperty("--my", `${event.clientY - box.top}px`);
      }
    }, { passive: true });
  }
}

// Small things in the air, drawn on a canvas behind the text: how many there
// are on a screen, how fast they go (part of the height in a second, down is
// positive), how far they sway, how large they are, and how each is drawn.
const round = (paint, size) => { paint.beginPath(); paint.arc(0, 0, size, 0, 7); paint.fill(); };
const GLYPHS = "xkO0KXNd%#*+:;".split("");
// The faces of the logo, as the page draws it, around its middle.
const gemFaces = [...(document.querySelector(".gem")?.querySelectorAll("polygon") ?? [])]
  .map((face) => face.getAttribute("points").split(" ").map((point) => point.split(",").map((value) => (value - 32) / 25)));
const AIR = {
  pollen: { count: 26, fall: [-0.012, 0.02], sway: 26, size: [1, 2.4], colors: ["255 226 170", "255 200 170"], alpha: 0.7, draw: round },
  embers: { count: 44, fall: [-0.16, -0.05], sway: 34, size: [0.9, 2.6], colors: ["255 176 74", "255 112 48", "255 226 150"], alpha: 0.95, flicker: true, draw: round },
  snow: { count: 60, fall: [0.03, 0.08], sway: 30, size: [0.8, 2.4], colors: ["255 255 255", "190 230 255"], alpha: 0.75, draw: round },
  fireflies: { count: 20, fall: [-0.02, 0.02], sway: 60, size: [1.4, 2.6], colors: ["214 255 140", "255 230 130"], alpha: 0.95, flicker: true, draw: round },
  spray: { count: 26, fall: [-0.04, -0.01], sway: 18, size: [0.8, 2], colors: ["255 255 255"], alpha: 0.6, draw: round },
  letters: { count: 34, fall: [0.02, 0.06], sway: 6, size: [11, 17], colors: ["255 180 60", "120 140 220", "200 90 90"], alpha: 0.3, flicker: true, draw: (paint, size, { glyph }) => { paint.font = `${size}px Hack, Consolas, monospace`; paint.fillText(glyph, 0, 0); } },
  // The outline of the logo, small and slowly turning.
  gems: { count: 11, fall: [-0.03, -0.012], sway: 40, size: [9, 24], colors: ["255 214 110"], alpha: 0.17, turn: true, draw: (paint, size) => {
    paint.beginPath();
    for (const points of gemFaces) {
      points.forEach(([x, y], k) => paint[k ? "lineTo" : "moveTo"](x * size, y * size));
      paint.closePath();
    }
    paint.stroke();
  } },
};
function fillAir(part, kinds, listen) {
  const canvas = element("canvas", { className: "dust" });
  canvas.setAttribute("aria-hidden", "true");
  part.append(canvas);
  const paint = canvas.getContext("2d");
  const between = ([low, high]) => low + Math.random() * (high - low);
  let [wide, high, things, kind, frame, last] = [0, 0, [], kinds[0], 0, 0];
  const fresh = (name) => {
    const { size, fall, colors } = AIR[name];
    return { name, x: Math.random(), y: Math.random(), size: between(size), fall: between(fall), color: colors[Math.floor(Math.random() * colors.length)], phase: Math.random() * 7, pace: 0.3 + Math.random() * 0.7, glyph: GLYPHS[Math.floor(Math.random() * GLYPHS.length)], life: 0, leaves: false };
  };
  const fill = () => {
    // Fewer on a phone, and not more on a huge screen than the eye can count.
    const count = Math.round(AIR[kind].count * Math.min(1.6, Math.max(0.45, (wide * high) / 1.3e6)));
    for (const thing of things) thing.leaves ||= thing.name !== kind;
    const here = things.filter((thing) => !thing.leaves);
    things = [...things.filter((thing) => thing.leaves), ...here.slice(0, count), ...Array.from({ length: Math.max(0, count - here.length) }, () => fresh(kind))];
  };
  new ResizeObserver(() => {
    const scale = Math.min(devicePixelRatio, 1.5);
    [wide, high] = [canvas.clientWidth, canvas.clientHeight];
    [canvas.width, canvas.height] = [wide * scale, high * scale];
    paint.setTransform(scale, 0, 0, scale, 0, 0);
    paint.lineWidth = 1.2;
    fill();
  }).observe(canvas);
  const draw = (time) => {
    frame = requestAnimationFrame(draw);
    const step = Math.min(0.05, (time - last) / 1000);
    last = time;
    paint.clearRect(0, 0, wide, high);
    things = things.filter((thing) => !(thing.leaves && thing.life <= 0));
    for (const thing of things) {
      const { sway, alpha, flicker, turn, draw: shape } = AIR[thing.name];
      thing.life = Math.min(1, Math.max(0, thing.life + (thing.leaves ? -step : step * 0.7)));
      // Speeds are for a window of 900 points, so tall parts are not faster.
      thing.y += (thing.fall * step * 900) / high;
      if (thing.y > 1.04) thing.y = -0.03;
      if (thing.y < -0.04) thing.y = 1.03;
      const beat = time / 1000 * thing.pace + thing.phase;
      const light = flicker ? 0.45 + 0.55 * Math.abs(Math.sin(beat * 1.9)) : 1;
      paint.save();
      paint.translate(thing.x * wide + Math.sin(beat) * sway, thing.y * high);
      if (turn) paint.rotate(Math.sin(beat * 0.4) * 0.7);
      paint.fillStyle = paint.strokeStyle = `rgb(${thing.color} / ${alpha * thing.life * light})`;
      shape(paint, thing.size, thing);
      paint.restore();
    }
  };
  part.addEventListener("away", ({ detail: away }) => {
    cancelAnimationFrame(frame);
    if (away) return;
    last = performance.now();
    frame = requestAnimationFrame(draw);
  });
  listen?.((index) => { kind = kinds[index]; fill(); });
}

if (!calm.matches && "IntersectionObserver" in window) {
  if (front) {
    moveIn();
    lightCards();
    // Each picture at the top has its own air, in the order of the pictures.
    const opening = document.querySelector(".opening");
    fillAir(opening, ["pollen", "embers", "snow", "spray", "embers", "fireflies"], (change) => opening.addEventListener("slide", ({ detail }) => change(detail)));
    for (const [part, kind] of [[".mine", "letters"], [".night", "snow"], [".why", "gems"], ["body > footer", "gems"]]) fillAir(document.querySelector(part), [kind]);
  }
  if (document.querySelector(".docs")) moveGuide();
  if (document.querySelector(".lost")) fillAir(document.querySelector(".lost"), ["embers"]);
  for (const part of document.querySelectorAll("#main > section, .lost, body > footer")) resting.observe(part);
}
}
