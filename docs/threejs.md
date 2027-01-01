# Games written for three.js

Scripts written for [three.js](https://threejs.org) run in the engine. Their
meshes, lights and cameras become objects of the engine, which draws them on
computers, on phones and in browsers. There is no web page around it, and
nothing to install.

![A figure in a red sweater on a floating island with trees, flowers and gold coins](https://arealengine.com/img/docs/sky-garden.webp "Sky garden, a small game written for three.js.")

`games/three_js` is the game in the picture. `cargo run -p real_demos --example
sky_garden` plays it.

## A first page

Make a JavaScript file in `scripts`, and put it on any object of the scene, such
as an empty one named "Page":

```js
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";

const scene = new THREE.Scene();
scene.background = new THREE.Color("skyblue");
const camera = new THREE.PerspectiveCamera(60, window.innerWidth / window.innerHeight, 0.1, 100);
camera.position.set(3, 2, 4);

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(window.innerWidth, window.innerHeight);
document.body.appendChild(renderer.domElement);
const controls = new OrbitControls(camera, renderer.domElement);

const cube = new THREE.Mesh(
	new THREE.BoxGeometry(),
	new THREE.MeshStandardMaterial({ color: "tomato" }),
);
const sun = new THREE.DirectionalLight(0xffffff, 3);
sun.position.set(2, 4, 3);
scene.add(cube, sun, new THREE.AmbientLight(0xffffff, 0.5));

renderer.setAnimationLoop((time) => {
	cube.rotation.y = time / 1000;
	controls.update();
	renderer.render(scene, camera);
});
```

A file that imports `three` and has no `export default` is a page like this. It
runs once from top to bottom when its object appears. When the object is gone, so is
everything the page made. When you save the file while the game runs, the page
begins anew.

A file with `export default class … extends Script` stays a
[usual script](javascript.md), and can import `three` as well, for example for
its vectors.

## What works

- **Scenes**: groups, meshes, `InstancedMesh`, lines, points, sprites, LOD,
  fog, and as the background a color, an image, an image of a whole sky or six
  images (`CubeTexture`)
- **Shapes**: all ready-made ones, extruded and turned ones, tubes, and your own
  `BufferGeometry`
- **Materials**: Basic, Lambert, Phong, Standard, Physical, Toon and Normal, with
  images, vertex colors and wireframes
- **Images**: files of the project, `DataTexture`, `CanvasTexture`, and textures
  that are moved, repeated and turned
- **Canvases**: everything of a 2D context, such as text, lines, pictures, shadows,
  clips, filters and all ways to mix colors
- **Pictures drawn into textures** with `WebGLRenderTarget`, for screens, mirrors
  and portals, and more cameras on top of the first one (`autoClear = false`)
- **Sharp menus**: what an `OrthographicCamera` draws on top of the world, such as a score or a
  menu, has the full resolution of the window, even if the world is drawn with less to be faster
- **Order**: `renderOrder` and `depthTest: false`
- **Light**: ambient, hemisphere, directional, point and spot lights, and shadows
- **Reflections**: smooth materials mirror `scene.environment`, which is an image of the surroundings,
  six images, or a small scene that `PMREMGenerator` bakes. Rough ones mirror it blurred
- **Movement**: `AnimationMixer`, clips, characters with bones, and curves
- **Clicks and touches**: `Raycaster`, and events for mouse, fingers and keys. A page
  that holds the mouse gives it back with Escape, as in browsers
- **Add-ons**: `GLTFLoader`, `SkeletonUtils`, `BufferGeometryUtils`,
  `RoundedBoxGeometry`, `RoomEnvironment`, `Sky`, `Octree`, `Capsule`, the
  controls Orbit, Map, Fly, FirstPerson, PointerLock and Drag, and
  `EffectComposer` with `UnrealBloomPass`, and `GTAOPass` or `SSAOPass` for darker corners
  (*ambient occlusion*). `scene.userData.edgeBlend = 0.1` lets things melt into the ground
  they stand on, over so many meters: that is the engine's own

Files are looked for in the project: `loader.load("models/hero.glb")` is
`models/hero.glb` in its folder.

## Text in canvases

Canvases first look for a font among the files of the project, by its name: a file
"Bangers-Regular.ttf" is `"32px Bangers"`. Then they take a font of the computer.
**Browsers do not lend their fonts** to the engine, so there everything else is
written in the engine's own font. Put every font you want into the project.

Emojis have no colors.

## Pictures drawn into textures

```js
const target = new THREE.WebGLRenderTarget(512, 256, { samples: 4 });
screen.material.map = target.texture;

renderer.setRenderTarget(target);
renderer.render(scene, cameraOnTheWall);
renderer.setRenderTarget(null);
renderer.render(scene, camera);
```

What is hidden or on another layer when `render` is called is not in that picture.
Things can only be in one place, though: if you move one between two calls, both
show where it was last. A picture drawn a single time waits until everything
in it is loaded. Pages cannot read its pixels or a `depthTexture`.

## Your own shaders

Shaders in GLSL work: whole ones in a `ShaderMaterial`, and changes to the usual
materials with `onBeforeCompile`. The engine translates them.

```js
const time = { value: 0 };
const material = new THREE.MeshStandardMaterial({ color: "teal" });
material.onBeforeCompile = (shader) => {
	shader.uniforms.time = time;
	shader.vertexShader = shader.vertexShader
		.replace("#include <common>", "#include <common>\nuniform float time;")
		.replace("#include <begin_vertex>", `#include <begin_vertex>
			transformed.y += sin(time + position.x * 4.0) * 0.1;`);
};
```

A changed material keeps the light, shadows, fog and reflections of the engine. As
usual with three.js, its shadow stays that of the shape itself. Give the object any
`customDepthMaterial`, and its shadow follows what the shader moves and cuts away; with
`alphaTest` or `clippingPlanes` it always does. The pieces have the names that
they have in three.js, such as `begin_vertex`, `map_fragment` or `opaque_fragment`, but
most of those that calculate light are empty, because the engine does that.

If a shader cannot be translated, the thing looks plain, and the console says why and
names the line. These are missing:

- Images that `vertexShader` reads, or more of them than a material has room for
- The lists of lights, such as `directionalLights`
- Shaders for `Points` and lines
- `switch`, and images handed to functions

Numbers can differ for each copy of an `InstancedMesh`, or of an
`InstancedBufferGeometry`: give its geometry an `InstancedBufferAttribute`, and read it
in the shader like any other attribute.

## The picture so far

`renderer.copyFramebufferToTexture(texture)` puts what is on the screen into a
`FramebufferTexture`, for example for a lens or for glass that bends what is behind it.
The graphics card copies the picture for that, which costs next to nothing. Only if the page
then draws more with the same camera, or begins another picture, the scenes are drawn once
more for the copy, without what another camera drew over them.

Water and glass with a `ShaderMaterial` have a faster way. A page can copy the picture so far
into a render target with WebGL's `blitFramebuffer`, in the `onBeforeRender` of a transparent mesh,
and read that target in its shader. The engine then gives the shader the picture that it has of
everything behind the surface, so nothing is drawn twice. With low quality, the shader gets
the color of the horizon instead.

## Split screens and small pictures

`setViewport`, `setScissor` and `setScissorTest` work, for two players on one
screen or a map in a corner:

```js
renderer.setScissorTest(true);
players.forEach(({ camera }, i) => {
	const half = innerWidth / 2;
	renderer.setViewport(i * half, 0, half, innerHeight);
	renderer.setScissor(i * half, 0, half, innerHeight);
	renderer.render(scene, camera);
});
```

Each part is a picture of its own, so bloom and other effects of the whole screen
do not reach into it. As in three.js, a `WebGLRenderer` counts from the bottom and a
`WebGPURenderer` from the top.

## Cut things open

`clippingPlanes` of a material or of the renderer cut things, such as a drink at its
level. Up to four count for one material, each cuts by itself, and shadows are cut too.
A camera whose near plane was laid on a slanted plane, as for portals, works as well.

## Sound

`AudioContext` works as in browsers, so a page can load sounds or calculate them itself:

```js
const context = new AudioContext();

// A short falling tone, as for a jump.
function jump() {
	const tone = context.createOscillator(), gain = context.createGain(), now = context.currentTime;
	tone.frequency.setValueAtTime(500, now);
	tone.frequency.exponentialRampToValueAtTime(120, now + 0.2);
	gain.gain.setValueAtTime(0.4, now);
	gain.gain.exponentialRampToValueAtTime(0.001, now + 0.2);
	tone.connect(gain).connect(context.destination);
	tone.start(now);
	tone.stop(now + 0.2);
}
addEventListener("keydown", (event) => event.code === "Space" && jump());
```

All nodes are there: tones, recorded sound, filters, echo from a room (`ConvolverNode`), a compressor, sound from a
place (`PannerNode`), an analyser and `OfflineAudioContext`. In a browser the game uses the browser's own.

Browsers stay silent until the player clicks or presses a key. The engine wakes the sound then by itself. These are
missing on computers and phones: `AudioWorklet`, microphones, and the sound of an `<audio>` element in an
`AudioContext`. `PannerNode` always uses `equalpower`, so there is no `HRTF`.

## Work beside the game

A **web worker** is a script that runs at the same time as the page, on another core of the processor. What takes
long, such as painting a texture or finding a way through a maze, then does not stop the picture. Put the worker
into a file of the project, such as `scripts/clouds.js`:

```js
// It has no window and no scene. It gets a message and answers with one.
onmessage = ({ data: { size, seed } }) => {
	const pixels = new Uint8Array(size * size * 4);
	for (let i = 0; i < pixels.length; i += 4) {
		const light = 160 + 60 * Math.sin(seed + i * 0.001);
		pixels.set([light, light, 255, 255], i);
	}
	// The list at the end is handed over without a copy, and is empty here afterwards.
	postMessage(pixels, [pixels.buffer]);
};
```

And in the page:

```js
const size = 256, worker = new Worker("clouds.js");
worker.onmessage = ({ data }) => {
	const texture = new THREE.DataTexture(data, size, size);
	texture.needsUpdate = true;
	sky.material.map = texture;
	sky.material.needsUpdate = true;
};
worker.onerror = ({ filename, lineno, message }) => console.error(`${filename}:${lineno} ${message}`);
worker.postMessage({ size, seed: 7 });
```

The page hears of answers in its next frame. In a browser this is the browser's own worker. On computers the engine
gives each one its own thread, with timers, `OffscreenCanvas` for flat pictures, `fetch` and `WebSocket`. Good to know:

- A worker is not a module, so it cannot use `import`. `importScripts("noise.js")` takes other files along, with their names as text.
- It cannot use the functions of the engine. Send what it finds out to the page.
- Messages can hold numbers, text, lists, objects, maps, dates and typed lists, but no functions and no canvases.
- `terminate()` ends a worker, and so does the end of the page.

## What is different

The editor's console says so when a page uses something that has no effect here.

- **Text of a page** is not shown, so HTML and CSS have nothing to appear on.
  Make menus and scores with the [interface of the engine](interface.md).
  `element.animate(…)` moves nothing either, but its `onfinish` and `finished` come at their time.
- **Your own shaders** run with a few limits, see [above](#your-own-shaders).
- **Shaders get ready by themselves** when something is first seen. In a browser it shows up a moment later then, and on computers the game may stand still for a moment.
  To avoid that, prepare it while loading: `renderer.compile(scene, camera)` makes the shaders of everything in a scene without drawing it, also of what is hidden, and of things you only add for
  this and take out again. `renderer.compileAsync(scene, camera)` does the same and waits until all is ready: draw your loading picture over the scene until then, and keep rendering meanwhile.
  Exported games can also build them [while the menu is open](projects.md#shaders-that-are-ready-before-the-first-level).
- **One sun.** Only one `DirectionalLight` has a direction and casts shadows.
  Lamps give light without shadows, up to 256 in one picture.
- **Models** are glTF files, as `.glb` or `.gltf`.
- **Effects** besides bloom and ambient occlusion are missing. So are `CubeCamera` and `clipIntersection`.
- **Loops over every pixel** or millions of numbers take much longer on computers
  and phones than in a browser, because scripts are not compiled there. Paint
  such images once and load them, or let a [worker](#work-beside-the-game) do it. A page may take up to a minute to begin.
- **Things from npm** do not work, except single files that need only `three`.
- **The internet**: `fetch`, `WebSocket` and `RTCPeerConnection` with its data channels work, so games in
  which players meet online do too. `fetch` only takes addresses with `http://` and `https://`, all data channels have to be made before
  `createOffer()`. Relays (TURN) work with `username` and `credential` in `iceServers`, also with `iceTransportPolicy: "relay"`.
- Colors are a little different where light is very bright.

## Together with the engine

A page can use all [functions of the engine](script-api.md) as well: sounds,
particles, saving, the interface and other objects of the scene.

```js
const score = find("Score"); // an object with a UiText

function collect(coin) {
	scene.remove(coin);
	score.text = "1";
	audio.play("coin");
	particles.play("glitter", vec(coin.position.x, coin.position.y, coin.position.z));
}
```

They work at the beginning of the page, in events, in timers and in every frame. They
do not work **after an `await`** and in a `.then(…)`, because the engine does not
listen there. Get objects before the first `await`, or do it in the next frame:

```js
const model = await new GLTFLoader().loadAsync("models/hero.glb");
scene.add(model.scene); // three.js always works
setTimeout(() => audio.play("coin")); // the engine, a moment later
```

What the page makes is not a part of the scene file. It is not in the editor's
list of objects, and it has no colliders of the engine. Walk on it with `Octree`
and `Capsule`, as `games/three_js/scripts/garden.js` does, or give the scene
colliders of its own.

## Speed

Every mesh is one object, as in three.js. A few thousand are fine. For grass,
stones and trees use `InstancedMesh`, or join them with `mergeGeometries`. Share
materials and shapes between meshes, which the engine then draws together.

Exported games that use three.js compile their JavaScript while they run, as browsers
do, with V8. That is several times faster for long calculations. The program gets larger,
and the [project settings](projects.md) can turn it off.

The Game tab of the editor runs scripts without that compiler. Long calculations in every
frame take longer there than in the exported game. What three.js
does with whole shapes is quick there too: `applyMatrix4`, `computeVertexNormals`,
`computeBoundingBox`, `computeBoundingSphere`, `toNonIndexed` and `mergeVertices`.
Prefer them to loops of your own over all points.
