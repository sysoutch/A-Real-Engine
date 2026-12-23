// Starts one of the games in this folder: index.html?game=coin_rush
// Add &style=low+poly to start in that style, and &webgl to try it without WebGPU, as in older browsers.

// `size` is that of game_bg.wasm in bytes. It only moves the loading bar. `back`
// is the color behind the picture that the visitor clicked.
const games = {
  coin_rush: { name: "Coin rush", sky: true, size: 25664439, back: "#c3d4dd", escape: true, touch: { stick: true, jump: true } },
  platformer: { name: "Platformer", size: 12600734, back: "#63abee", touch: { sides: true, jump: true } },
  landscape: { name: "Landscape", size: 11961981, back: "#9abbdb", mouse: true, sky: true, touch: { stick: true, places: 10 } },
};

const parameters = new URLSearchParams(location.search);
const id = Object.hasOwn(games, parameters.get("game") ?? "") ? parameters.get("game") : "coin_rush";
const game = games[id];
const message = document.getElementById("message");
const bar = document.getElementById("bar");

document.title = `${game.name} – A Real Engine`;
message.textContent = `Loading ${game.name}`;
document.documentElement.style.setProperty("--back", game.back);

// The engine reads the style from here, and writes it when the game changes it.
if (parameters.has("style")) document.documentElement.dataset.style = parameters.get("style");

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
// Called right after the game drew, while its picture can still be read.
let afterDrawing = null;
const ask = window.requestAnimationFrame.bind(window);
window.requestAnimationFrame = (draw) => ask((time) => {
  drawn += 1;
  draw(time);
  afterDrawing?.();
});

// A large number in a few letters: 1234567 becomes 1.2M.
function short(number) {
  if (number >= 1e6) return `${(number / 1e6).toFixed(1)}M`;
  if (number >= 1e4) return `${Math.round(number / 1e3)}k`;
  if (number >= 1e3) return `${(number / 1e3).toFixed(1)}k`;
  return String(number);
}

const QUALITIES = [["auto", "Auto"], ["low", "Low"], ["medium", "Medium"], ["high", "High"], ["ultra", "Ultra"]];
const VIEWS = [["material", "Material"], ["solid", "Solid"], ["wire", "Wireframe"]];
const OWN = ["own", "As in the game"];
const MOODS = [OWN, ...["Natural", "Vivid", "Warm", "Cold", "Cinematic", "Dreamy", "Noir", "Retro"].map((name) => [name, name])];
const SKIES = [OWN, ...["Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora", "Candy"].map((name) => [name, name])];
const FIXES = [["on", "On"], ["off", "Off"]];
const fingers = matchMedia("(hover: none) and (pointer: coarse)").matches;

// The quality the visitor chose last, or what suits the device: a phone
// starts with "auto", which steps down by itself when the game gets slow.
function quality() {
  let saved = null;
  try { saved = localStorage.getItem("quality"); } catch { /* A private window may refuse. */ }
  return QUALITIES.some(([name]) => name === saved) ? saved : fingers ? "auto" : "high";
}
// The game reads this from the page, see `follow_page_quality` in the engine.
document.documentElement.dataset.quality = parameters.get("quality") ?? quality();
// See `follow_page_view` in the engine.
document.documentElement.dataset.view = VIEWS.some(([name]) => name === parameters.get("view")) ? parameters.get("view") : "material";

// Mood and sky are laid over what the game has. A link can choose them:
// ?game=landscape&sky=Night&mood=Cold
const chosen = (name, choices) => choices.some(([choice]) => choice === parameters.get(name)) ? parameters.get(name) : "own";
document.documentElement.dataset.mood = chosen("mood", MOODS);
if (game.sky) document.documentElement.dataset.sky = chosen("sky", SKIES);
// See `follow_page_view` in the engine. On, unless the visitor turned it off.
if (game.mouse) {
  let saved = null;
  try { saved = localStorage.getItem("mouseFix"); } catch { /* It is on then. */ }
  document.documentElement.dataset.mouseFix = saved === "off" ? "off" : "on";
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
  const speed = document.createElement("div");
  speed.id = "speed";
  const parts = ["Pictures per second", "Draw calls: how often the graphics card is told to draw", "Triangles in view, of all triangles in the scene"].map((title) => {
    const part = document.createElement("span");
    part.title = title;
    speed.append(part);
    return part;
  });
  // A choice that the game reads from an attribute of the page.
  const chooser = (label, about, attribute, choices, remember) => {
    const choice = document.createElement("label");
    choice.className = "choice";
    const select = document.createElement("select");
    select.setAttribute("aria-label", about);
    for (const [name, text] of choices) select.append(new Option(text, name));
    select.value = document.documentElement.dataset[attribute];
    select.addEventListener("change", () => {
      document.documentElement.dataset[attribute] = select.value;
      if (remember) {
        try { localStorage.setItem(attribute, select.value); } catch { /* It still holds for this visit. */ }
      }
      canvas?.focus();
    });
    // The engine listens to every key on the page. A choice made with the
    // keyboard must not also steer the game.
    for (const type of ["keydown", "keyup"]) select.addEventListener(type, (event) => event.stopPropagation());
    choice.append(label, select);
    return choice;
  };
  // The choices fold away behind a button. They start open where there is
  // room for them next to the game.
  const choices = Object.assign(document.createElement("div"), { id: "choices" });
  choices.append(
    chooser("Quality", "Quality of the picture", "quality", QUALITIES, true),
    chooser("Mood", "Mood of the picture", "mood", MOODS, false),
  );
  if (game.sky) choices.append(chooser("Sky", "Sky and light", "sky", SKIES, false));
  // How things are drawn: as they are, in plain gray to see their shapes,
  // or only the edges of their triangles. Not remembered: it is for a look.
  choices.append(chooser("View", "How things are drawn", "view", VIEWS, false));
  // For games where the mouse turns the view.
  if (game.mouse && !fingers) choices.append(chooser("Mouse fix", "Leave out false jumps of the mouse, which browsers report now and then", "mouseFix", FIXES, true));
  const toggle = Object.assign(document.createElement("button"), { id: "settings", type: "button", textContent: "Settings" });
  toggle.setAttribute("aria-controls", "choices");
  const fold = (open) => {
    choices.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
  };
  fold(innerWidth >= 1000 && innerHeight >= 500);
  toggle.addEventListener("click", (event) => {
    fold(choices.hidden);
    // After a click the keys belong to the game again. Someone who pressed
    // the button with the keyboard goes on to the choices.
    if (event.detail > 0) canvas?.focus();
  });
  // As with the choices, keys pressed here are not meant for the game.
  for (const type of ["keydown", "keyup"]) toggle.addEventListener(type, (event) => event.stopPropagation());
  panel.append(choices, speed, toggle);
  // On a page of its own, a way back to the website.
  if (window.top === window) {
    const back = Object.assign(document.createElement("a"), { id: "back", href: "../", textContent: "Website" });
    panel.append(back);
  }
  document.body.append(panel);
  // On a narrow screen the panel takes several rows. The buttons for
  // fingers stand above it, however high it is.
  new ResizeObserver(() => {
    const top = panel.getBoundingClientRect().top;
    document.documentElement.style.setProperty("--panel", `${Math.round(innerHeight - top - 12)}px`);
  }).observe(panel);

  const set = (part, text) => {
    if (part.textContent !== text) part.textContent = text;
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
      set(parts[1], `${draws} draw calls`);
      set(parts[2], `${short(triangles)} of ${short(all)} triangles`);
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

// Passes the file on while counting how much of it has arrived.
function counted(response) {
  let loaded = 0;
  const counter = new TransformStream({
    transform(chunk, controller) {
      loaded += chunk.byteLength;
      bar.value = Math.min(loaded / game.size, 1);
      if (loaded >= game.size) message.textContent = `Starting ${game.name}`;
      controller.enqueue(chunk);
    },
  });
  return new Response(response.body.pipeThrough(counter), {
    headers: { "content-type": "application/wasm" },
  });
}

// After the start, preparing the graphics takes a moment. Resolves when the
// canvas shows more than one color, or after ten seconds. The picture of a
// game can only be read in the moment it was drawn: later the browser has
// taken it away, and every look found an empty canvas.
function firstPicture(canvas) {
  const small = document.createElement("canvas");
  small.width = small.height = 8;
  const context = small.getContext("2d", { willReadFrequently: true });
  return new Promise((resolve) => {
    const done = () => {
      afterDrawing = null;
      clearTimeout(tooLong);
      resolve();
    };
    const tooLong = setTimeout(done, 10000);
    if (!canvas) return done();
    afterDrawing = () => {
      context.clearRect(0, 0, 8, 8);
      context.drawImage(canvas, 0, 0, 8, 8);
      const { data } = context.getImageData(0, 0, 8, 8);
      if (data.some((value, index) => Math.abs(value - data[index % 4]) > 12)) done();
    };
  });
}

try {
  const [{ default: start }, response] = await Promise.all([
    import(`./${id}/game.js`),
    fetch(`${id}/game_bg.wasm`),
  ]);
  if (!response.ok) throw new Error(`game_bg.wasm: ${response.status}`);
  await start({ module_or_path: counted(response) });
  const canvas = document.querySelector("canvas");
  canvas?.focus();
  await firstPicture(canvas);
  document.getElementById("status").remove();
  showPanel(canvas);
  // Also on a laptop with a touch screen, once it is touched.
  if (fingers) showTouch(canvas);
  else window.addEventListener("touchstart", () => showTouch(canvas), { once: true, passive: true });
} catch (error) {
  console.error(error);
  bar.remove();
  message.textContent = location.protocol === "file:"
    ? "The game only starts from a web server, not from a file on disk."
    : `${game.name} could not start in this browser. It needs WebGPU or WebGL2.`;
}
