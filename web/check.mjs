// Plays the website's games in a Chrome of its own, as a phone with two
// fingers, and fails when a picture is black or the browser complains. The
// compiler for shaders in browsers is stricter than the one on Windows, so run
// this after every change to a shader.
//   node website/tools/serve.mjs, then
//   node web/check.mjs [address] [folder for pictures] [first of six free ports]
import { inChrome, wait } from "./chrome.mjs";

const [address = "http://localhost:8090", pictures, port = "9451"] = process.argv.slice(2);

const play = (query, port) => {
  const phone = { port, name: query.replace(/\W+/g, "-"), size: [812, 375], phone: true, pictures };
  return inChrome(phone, async ({ send, run, look, problems }) => {
    const touch = (type, ...fingers) => send("Input.dispatchTouchEvent", { type, touchPoints: fingers.map(([x, y, id]) => ({ x, y, id })) });
    await send("Page.navigate", { url: `${address}/play/?game=${query}` });
    for (let tries = 0; tries < 60 && !(await run(`!!document.querySelector("#touch button") || !!document.querySelector("canvas") && !document.querySelector("#status")`)); tries++) await wait(500);
    await wait(3000);
    const first = await look("start");
    if (query.startsWith("coin_rush")) {
      // The Play button at the left.
      await touch("touchStart", [130, 187, 0]);
      await wait(150);
      await touch("touchEnd");
      await wait(1200);
    }
    // Coin rush draws its own stick and button.
    const [left, right] = query.startsWith("coin_rush") ? [[84, 249], [745, 270]] : await run(`[document.querySelector("#stick") ?? document.querySelector("#touch .right"), document.querySelector("#touch .jump, #touch .place")].map((part) => { const box = part.getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; })`);
    await touch("touchStart", [...left, 0]);
    await touch("touchMove", [left[0], left[1] - 45, 0]);
    await wait(500);
    await touch("touchStart", [left[0], left[1] - 45, 0], [...right, 1]);
    await wait(300);
    const second = await look("play");
    await touch("touchEnd");
    if (first < 60 || second < 60) problems.add(`the picture is black (${first}, ${second})`);
    return (await run(`document.querySelector("#speed")?.innerText`))?.replaceAll("\n", ", ");
  });
};

const games = ["landscape", "coin_rush", "platformer"];
const found = await Promise.all(games.flatMap((game) => [game, `${game}&webgl`]).map((query, index) => play(query, Number(port) + index)));
process.exit(found.some(Boolean) ? 1 : 0);
