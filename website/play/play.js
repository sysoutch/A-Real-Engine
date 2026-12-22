// Starts one of the games in this folder: index.html?game=coin_rush
// Add &style=low+poly to start in that style, and &webgl to try it without WebGPU, as in older browsers.

// `size` is that of game_bg.wasm in bytes. It only moves the loading bar. `back`
// is the color behind the picture that the visitor clicked.
const games = {
  coin_rush: { name: "Coin rush", size: 25727796, back: "#c3d4dd", escape: true },
  platformer: { name: "Platformer", size: 12466221, back: "#63abee" },
  landscape: { name: "Landscape", size: 9679120, back: "#9abbdb" },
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

// After the start, preparing the graphics takes a moment. Resolves when the canvas
// shows more than one color, or after ten seconds.
async function firstPicture(canvas) {
  const small = document.createElement("canvas");
  small.width = small.height = 8;
  const context = small.getContext("2d", { willReadFrequently: true });
  const end = performance.now() + 10000;
  while (canvas && performance.now() < end) {
    await new Promise(requestAnimationFrame);
    context.clearRect(0, 0, 8, 8);
    context.drawImage(canvas, 0, 0, 8, 8);
    const { data } = context.getImageData(0, 0, 8, 8);
    if (data.some((value, index) => Math.abs(value - data[index % 4]) > 12)) return;
  }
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
} catch (error) {
  console.error(error);
  bar.remove();
  message.textContent = location.protocol === "file:"
    ? "The game only starts from a web server, not from a file on disk."
    : `${game.name} could not start in this browser. It needs WebGPU or WebGL2.`;
}
