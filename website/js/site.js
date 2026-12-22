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

// Starts a game in the place of its picture. Only one runs at a time.
let stop = () => {};

for (const stage of document.querySelectorAll(".stage")) {
  const button = stage.querySelector("[data-start]");
  button.addEventListener("click", (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    stop();

    const { game, title } = stage.dataset;
    const frame = make("iframe", { src: `play/index.html?game=${game}`, title, allow: "fullscreen; gamepad; autoplay" });
    const bar = make("div", { className: "playbar" });
    const end = iconButton("stop", `Stop ${title}`);
    const full = iconButton("full", "Full screen");
    bar.append(end);
    if (document.fullscreenEnabled) bar.append(full);

    stop = () => {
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
    stage.append(frame, bar);
    frame.focus({ preventScroll: true });
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    stage.scrollIntoView({ block: "center", behavior: calm ? "auto" : "smooth" });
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
  const toggle = iconButton("pause", "Pause the clips");
  toggle.className = "toggle";
  toggle.addEventListener("click", () => {
    paused = !paused;
    toggle.replaceChildren(...iconButton(paused ? "play" : "pause", paused ? "Play the clips" : "Pause the clips").childNodes);
    update();
  });
  list.before(toggle);
}

// A small game in the foot of the page: eight coins to collect, as in Coin
// rush. Without this file there is only the sentence.
const COINS = 8;
const said = [
  "Eight coins are lying around down here. Somebody should pick them up.",
  "Seven left. The red ball is not in this footer, so take your time.",
  "Six left.",
  "Five left. This is going well.",
  "Four left. Halfway there.",
  "Three left.",
  "Two left. No pressure.",
  "One left. It knows.",
];
for (const pocket of document.querySelectorAll("[data-coins]")) {
  const text = pocket.querySelector(".pocket-text");
  const row = make("div", { className: "coins" });
  const again = iconButton("play", "Drop them again");
  again.className = "toggle";
  let left = COINS;
  const start = () => {
    left = COINS;
    text.textContent = said[0];
    again.hidden = true;
    row.replaceChildren(...Array.from({ length: COINS }, () => {
      const coin = make("button", { type: "button", className: "coin" });
      coin.setAttribute("aria-label", "Collect a coin");
      coin.append(make("img", { src: pocket.dataset.coins, alt: "", width: 40, height: 40 }));
      coin.addEventListener("click", () => {
        coin.classList.add("taken");
        coin.disabled = true;
        left -= 1;
        if (left > 0) {
          text.textContent = said[COINS - left];
          // The next coin gets the focus, so the keyboard can go on.
          row.querySelector(".coin:not(.taken)")?.focus({ preventScroll: true });
          return;
        }
        text.replaceChildren("All eight. That was the whole game. ", make("a", { href: pocket.dataset.coins.replace("img/logo-small.webp", "") + "play/?game=coin_rush", textContent: "The real one has a hero and a red ball." }));
        again.hidden = false;
        again.focus({ preventScroll: true });
      });
      return coin;
    }));
  };
  again.addEventListener("click", start);
  pocket.append(row, again);
  start();
}
