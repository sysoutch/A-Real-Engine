# Games written for three.js

Scripts written for [three.js](https://threejs.org) run in the engine. Their
meshes, lights and cameras become objects of the engine, which draws them on
computers, on phones and in browsers. There is no web page around it, and
nothing to install.

![A figure in a red sweater on a floating island with trees, flowers and gold coins](../website/img/docs/sky-garden.webp "Sky garden, a small game written for three.js.")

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
- **Order**: `renderOrder` and `depthTest: false`
- **Light**: ambient, hemisphere, directional, point and spot lights, and shadows
- **Movement**: `AnimationMixer`, clips, characters with bones, and curves
- **Clicks and touches**: `Raycaster`, and events for mouse, fingers and keys
- **Add-ons**: `GLTFLoader`, `SkeletonUtils`, `BufferGeometryUtils`,
  `RoundedBoxGeometry`, `RoomEnvironment`, `Sky`, `Octree`, `Capsule`, the
  controls Orbit, Map, Fly, FirstPerson, PointerLock and Drag, and
  `EffectComposer` with `UnrealBloomPass`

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

A changed material keeps the light, shadows, fog and mirror images of the engine. As
usual with three.js, its shadow stays that of the shape itself. Give the object any
`customDepthMaterial`, and its shadow follows what the shader moves and cuts away; with
`alphaTest` or `clippingPlanes` it always does. The pieces have the names that
they have in three.js, such as `begin_vertex`, `map_fragment` or `opaque_fragment`, but
most of those that calculate light are empty, because the engine does that.

If a shader cannot be translated, the thing looks plain, and the console says why and
names the line. These are missing:

- Numbers that differ for each copy of an `InstancedMesh`, besides its place and color
- Images that `vertexShader` reads, or more of them than a material has room for
- The lists of lights, such as `directionalLights`
- Shaders for `Points` and lines
- `switch`, and images handed to functions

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

## What is different

The editor's console says so when a page uses something that has no effect here.

- **Text of a page** is not shown, so HTML and CSS have nothing to appear on.
  Make menus and scores with the [interface of the engine](interface.md).
- **Your own shaders** run with a few limits, see [above](#your-own-shaders).
- **One sun.** Only one `DirectionalLight` has a direction and casts shadows.
  Lamps give light without shadows, up to 256 in one picture.
- **Models** are glTF files, as `.glb` or `.gltf`.
- **Effects** besides bloom are missing. So are `CubeCamera`, `clipIntersection` and stencils.
- **Loops over every pixel** or millions of numbers take much longer on computers
  and phones than in a browser, because scripts are not compiled there. Paint
  such images once and load them. A page may take up to a minute to begin.
- **Things from npm** do not work, except single files that need only `three`.
- `fetch` and other ways into the internet do not exist.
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

On a computer, a small JavaScript engine without a compiler of its own runs the
scripts. Long calculations in every frame take longer there than in a browser.
