// Models of the project with movements, bones, and light from surroundings.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";
import * as SkeletonUtils from "three/addons/utils/SkeletonUtils.js";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0xa8c8d8);
const camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 100);
camera.position.set(3, 2.6, 7);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
renderer.shadowMap.enabled = true;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
document.body.append(renderer.domElement);
scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment(), 0.04).texture;
const controls = new OrbitControls(camera, renderer.domElement);
controls.target.set(0, 0.9, 0);
controls.enableDamping = true;
const sun = new THREE.DirectionalLight(0xffffff, 2);
sun.position.set(4, 8, 3);
sun.castShadow = true;
scene.add(sun);
const ground = new THREE.Mesh(new THREE.CircleGeometry(6, 48).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0xb8a888 }));
ground.receiveShadow = true;
scene.add(ground);

const model = await new GLTFLoader().setPath("models/").loadAsync("hero.glb");
console.log("movements:", model.animations.map((clip) => clip.name).join(", "));
const mixers = [];
const names = ["idle", "run", "jump"];
names.forEach((name, i) => {
  const copy = SkeletonUtils.clone(model.scene);
  copy.position.x = i * 1.8 - 1.8;
  copy.traverse((part) => { part.castShadow = part.isMesh === true; });
  scene.add(copy);
  const mixer = new THREE.AnimationMixer(copy);
  const clip = model.animations.find((one) => one.name.toLowerCase().includes(name)) ?? model.animations[i % model.animations.length];
  if (clip) mixer.clipAction(clip).play();
  mixers.push(mixer);
});
const mirror = new THREE.Mesh(new THREE.SphereGeometry(0.5, 32, 24), new THREE.MeshStandardMaterial({ metalness: 1, roughness: 0.15 }));
mirror.position.set(0, 0.5, 2);
mirror.castShadow = true;
scene.add(mirror);
let time = 0;
renderer.setAnimationLoop(() => {
  // The same moment in every picture.
  time = Math.min(time + 1 / 60, 0.8);
  mixers.forEach((mixer) => mixer.setTime(time));
  controls.update();
  renderer.render(scene, camera);
});
