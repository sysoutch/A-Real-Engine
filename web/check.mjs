// Plays the website's games in a Chrome of its own, as a phone with two
// fingers, and fails when a picture is black or the browser complains. The
// compiler for shaders in browsers is stricter than the one on Windows, so run
// this after every change to a shader.
//   node ../a-real-engine-website/tools/serve.mjs, then
//   node web/check.mjs [address] [folder for pictures] [first of eighteen free ports]
// A game that is not on the website comes from web/build.ps1 and web/serve.mjs:
//   node web/check.mjs http://localhost:8080 <folder> 9451 glyph_mine
import { inChrome, wait } from "./chrome.mjs";

const [address = "http://localhost:8090", pictures, port = "9451", build] = process.argv.slice(2);

// Games that draw their own menu, stick and button, and where those are.
const own = {
  coin_rush: { play: [130, 187], stick: [84, 249], button: [745, 270] },
  glyph_mine: { play: [406, 219], stick: [76, 263], button: [745, 270] },
  // The wall, and two of the glasses.
  custom_shaders: { play: [406, 80], stick: [250, 205], button: [430, 205] },
  // Turns first, then walks and digs.
  gem_digger: { play: [406, 187], stick: [92, 272], button: [682, 335] },
  // Jumps first, then walks with one thumb and jumps with the other.
  sky_garden: { play: [600, 200], stick: [150, 250], button: [600, 250] },
  // Takes the wheel, then steers to the right with one thumb and goes ahead with the other.
  car_maker: { play: [660, 330], stick: [122, 240], button: [760, 322], holds: 2500 },
  ship_maker: { play: [660, 330], stick: [122, 240], button: [760, 322], holds: 2500 },
  // Switches ASCII on, then walks with one thumb and jumps with the other.
  hybrid: { play: [482, 50], stick: [90, 300], button: [765, 335] },
  // Takes the plasma cannon, then walks and fires.
  meltdown: { play: [426, 345], stick: [66, 309], button: [765, 328] },
  // Waits for the lights, then goes ahead with one finger and steers to the right with the other.
  race: { play: [406, 24], stick: [96, 280], button: [151, 335], holds: 4000 },
  // Only to watch.
  quiet_room: { play: [400, 200], stick: [200, 200], button: [600, 200] },
  walkers: { play: [400, 200], stick: [200, 200], button: [600, 200] },
};

const play = (query, port) => {
  const phone = { port, name: query.replace(/\W+/g, "-"), size: [812, 375], phone: true, pictures };
  const [game, renderer = ""] = query.split("&");
  return inChrome(phone, async ({ send, run, look, problems }) => {
    const touch = (type, ...fingers) => send("Input.dispatchTouchEvent", { type, touchPoints: fingers.map(([x, y, id]) => ({ x, y, id })) });
    await send("Page.navigate", { url: build ? `${address}/${game}/?${renderer}` : `${address}/play/${query.replace("&", "/?")}${query.includes("&") ? "" : "/"}` });
    for (let tries = 0; tries < 60 && !(await run(`!!document.querySelector("#touch button") || !!document.querySelector("canvas") && !document.querySelector("#status")`)); tries++) await wait(500);
    await wait(3000);
    let first = await look("start");
    // A busy computer needs longer for the first picture.
    for (let tries = 0; first < 60 && tries < 10; tries++) await wait(1000).then(async () => (first = await look("start")));
    const places = own[game];
    if (places) {
      await touch("touchStart", [...places.play, 0]);
      await wait(150);
      await touch("touchEnd");
      await wait(1200);
    }
    // Only the website's page has buttons for games without their own. Elsewhere such a game gets keys.
    const hasButtons = places || (await run(`!!document.querySelector("#touch .jump, #touch .place")`));
    if (!hasButtons) {
      const key = (type, code, key, number) => send("Input.dispatchKeyEvent", { type, code, key, windowsVirtualKeyCode: number });
      await key("keyDown", "KeyD", "d", 68);
      await wait(800);
      await key("keyDown", "Space", " ", 32);
      await wait(300);
    }
    const [left, right] = !hasButtons ? [] : places ? [places.stick, places.button] : await run(`[document.querySelector("#stick") ?? document.querySelector("#touch .right"), document.querySelector("#touch .jump, #touch .place")].map((part) => { const box = part.getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; })`);
    if (hasButtons) {
      // A stick is pushed up, and a button is only held down.
      const up = places?.holds ? left : [left[0], left[1] - 45];
      await touch("touchStart", [...left, 0]);
      await touch("touchMove", [...up, 0]);
      await wait(500);
      await touch("touchStart", [...up, 0], [...right, 1]);
      await wait(places?.holds ?? 300);
    }
    const second = await look("play");
    await touch("touchEnd");
    if (first < 60 || second < 60) problems.add(`the picture is black (${first}, ${second})`);
    // Pages without a counter say how many pictures there are in two seconds.
    const count = `new Promise((done) => { let pictures = 0; const start = performance.now(); const next = (now) => now - start < 2000 ? (pictures++, requestAnimationFrame(next)) : done(pictures / 2 + " a second"); requestAnimationFrame(next); })`;
    return (await run(`document.querySelector("#speed")?.innerText ?? ${count}`))?.replaceAll("\n", ", ");
  });
};

// The website says which games it has now.
const games = build ? [build] : (await (await fetch(`${address}/play/games.txt`)).text()).trim().split("\n").map((line) => line.split(" ")[0]);
// One after the other: several games at once slow the computer down, and what
// they say about their speed is worth nothing.
let bad = false;
for (const [index, query] of games.flatMap((game) => [game, `${game}&webgl`]).entries()) bad = (await play(query, Number(port) + index)) || bad;
process.exit(bad ? 1 : 0);
