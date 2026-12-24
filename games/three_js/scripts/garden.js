// A small game written for three.js, the way it would be written for a page in
// a browser. A Real Engine runs it: every mesh becomes an object of the engine.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { Octree } from "three/addons/math/Octree.js";
import { Capsule } from "three/addons/math/Capsule.js";
import { makeIslands, ISLANDS } from "./islands.js";
import { makeControls } from "./controls.js";

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(window.devicePixelRatio);
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.shadowMap.enabled = true;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
document.body.appendChild(renderer.domElement);

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x9fd0ea);
scene.fog = new THREE.Fog(0x9fd0ea, 30, 90);
const camera = new THREE.PerspectiveCamera(55, window.innerWidth / window.innerHeight, 0.1, 200);
window.addEventListener("resize", () => {
	camera.aspect = window.innerWidth / window.innerHeight;
	camera.updateProjectionMatrix();
	renderer.setSize(window.innerWidth, window.innerHeight);
});

scene.add(new THREE.HemisphereLight(0xcfe8ff, 0x8a7a58, 1.6));
const sun = new THREE.DirectionalLight(0xfff0d2, 3.2);
sun.position.set(8, 14, 6);
sun.castShadow = true;
scene.add(sun);

// The ground that the hero stands on, and what only looks nice.
const { ground, plants, clouds } = makeIslands();
scene.add(ground, plants, clouds);
const world = new Octree().fromGraphNode(ground);

// Everything of the engine is there too, such as its interface. It listens
// before the first `await`, and later in every frame.
const label = find("Coins");
if (input.touch()) find("Help").text = "Left thumb to walk, right thumb to look around, tap to jump";

const loader = new GLTFLoader().setPath("models/");
const [hero, coin] = await Promise.all([loader.loadAsync("hero.glb"), loader.loadAsync("coin.glb")]);

const player = hero.scene;
player.traverse((part) => { part.castShadow = part.isMesh; });
scene.add(player);
const mixer = new THREE.AnimationMixer(player);
const moves = Object.fromEntries(hero.animations.map((clip) => [clip.name, mixer.clipAction(clip)]));
let current = moves.Idle.play();
function show(name, speed = 1) {
	const next = moves[name];
	next.timeScale = speed;
	if (next === current) return;
	next.reset().play();
	current.crossFadeTo(next, 0.15);
	current = next;
}

const coins = [];
for (const { x, y, z, size } of ISLANDS) {
	for (let i = 0; i < 2; i++) {
		const one = coin.scene.clone();
		const angle = i * Math.PI + x;
		one.position.set(x + Math.cos(angle) * size * 0.55, y + 0.9, z + Math.sin(angle) * size * 0.55);
		one.traverse((part) => { part.castShadow = part.isMesh; });
		scene.add(one);
		coins.push(one);
	}
}
const all = coins.length;

const body = new Capsule(new THREE.Vector3(), new THREE.Vector3(), 0.35);
const speed = new THREE.Vector3();
let isOnGround = false;
let turn = 0;
function begin() {
	body.start.set(0, 0.36, 2);
	body.end.set(0, 1.1, 2);
	speed.set(0, 0, 0);
}
begin();

const controls = makeControls(renderer.domElement);
const way = new THREE.Vector3();
const up = new THREE.Vector3(0, 1, 0);

function walk(dt) {
	const stick = controls.stick();
	way.set(stick.x, 0, stick.y).applyAxisAngle(up, controls.around);
	const grip = 1 - Math.exp(-(isOnGround ? 12 : 3) * dt);
	speed.x += (way.x * 5 - speed.x) * grip;
	speed.z += (way.z * 5 - speed.z) * grip;
	speed.y -= 20 * dt;
	if (controls.jumps() && isOnGround) speed.y = 9;
	body.translate(speed.clone().multiplyScalar(dt));

	const hit = world.capsuleIntersect(body);
	isOnGround = false;
	if (hit) {
		isOnGround = hit.normal.y > 0.5;
		if (hit.normal.dot(speed) < 0) speed.addScaledVector(hit.normal, -hit.normal.dot(speed));
		if (hit.depth > 1e-9) body.translate(hit.normal.multiplyScalar(hit.depth));
	}
	if (body.start.y < -12) begin();

	player.position.copy(body.start).y -= body.radius;
	const pace = Math.hypot(speed.x, speed.z);
	if (pace > 0.5) {
		// This model looks along -Z.
		const wanted = Math.atan2(-speed.x, -speed.z);
		turn += Math.atan2(Math.sin(wanted - turn), Math.cos(wanted - turn)) * Math.min(1, dt * 12);
		player.rotation.y = turn;
	}
	if (!isOnGround) show("Jump");
	else if (pace > 0.5) show("Run", pace / 4);
	else show(coins.length ? "Idle" : "Cheer");
}

function collect(time) {
	for (const one of [...coins]) {
		one.rotation.y = time * 2.5;
		if (one.position.distanceTo(body.end) > 0.95) continue;
		coins.splice(coins.indexOf(one), 1);
		scene.remove(one);
		label.text = `${all - coins.length} / ${all}`;
		audio.play("coin", { variation: 0.05 });
		particles.play("glitter", vec(one.position.x, one.position.y, one.position.z));
	}
}

const eye = new THREE.Vector3();
const target = new THREE.Vector3();
function follow(dt, atOnce) {
	target.copy(player.position).y += 1.2;
	eye.setFromSphericalCoords(7.5, controls.above, controls.around).add(target);
	camera.position.lerp(eye, atOnce ? 1 : 1 - Math.exp(-8 * dt));
	camera.lookAt(target);
	// The light goes along, so that shadows are sharp where the hero is.
	sun.target.position.copy(player.position);
	sun.target.updateMatrixWorld();
	sun.position.copy(player.position).add(new THREE.Vector3(8, 14, 6));
}
follow(0, true);

const clock = new THREE.Clock();
renderer.setAnimationLoop(() => {
	const dt = Math.min(clock.getDelta(), 0.05);
	for (let i = 0; i < 3; i++) walk(dt / 3);
	collect(clock.elapsedTime);
	mixer.update(dt);
	clouds.rotation.y += dt * 0.01;
	follow(dt);
	renderer.render(scene, camera);
});
