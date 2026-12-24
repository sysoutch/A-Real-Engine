// Materials next to each other in the light of a sun, a lamp and a spotlight.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x87a7c7);
const camera = new THREE.PerspectiveCamera(50, innerWidth / innerHeight, 0.1, 200);
camera.position.set(0, 5, 11);
camera.lookAt(0, 1, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
renderer.shadowMap.enabled = true;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
document.body.appendChild(renderer.domElement);

const sun = new THREE.DirectionalLight(0xfff2dd, 2.5);
sun.position.set(6, 10, 5);
sun.castShadow = true;
sun.shadow.mapSize.set(2048, 2048);
for (const side of ["left", "bottom"]) sun.shadow.camera[side] = -12;
for (const side of ["right", "top"]) sun.shadow.camera[side] = 12;
scene.add(sun, new THREE.HemisphereLight(0xbfd8ff, 0x6b5a45, 1.2));
const lamp = new THREE.PointLight(0xff7730, 40, 12);
lamp.position.set(-5, 1.5, 3);
const spot = new THREE.SpotLight(0x55aaff, 200, 20, 0.35, 0.4);
spot.position.set(5, 6, 5);
spot.target.position.set(4.5, 0, 1);
scene.add(lamp, spot, spot.target);

const ground = new THREE.Mesh(new THREE.PlaneGeometry(40, 40), new THREE.MeshStandardMaterial({ color: 0x708060, roughness: 0.95 }));
ground.rotation.x = -Math.PI / 2;
ground.receiveShadow = true;
scene.add(ground);

const color = 0xd84a3a;
const materials = [
  new THREE.MeshBasicMaterial({ color }),
  new THREE.MeshLambertMaterial({ color }),
  new THREE.MeshPhongMaterial({ color, shininess: 80, specular: 0x666666 }),
  new THREE.MeshStandardMaterial({ color, roughness: 0.4 }),
  new THREE.MeshStandardMaterial({ color, roughness: 0.3, metalness: 0.9 }),
  new THREE.MeshToonMaterial({ color }),
  new THREE.MeshNormalMaterial(),
  new THREE.MeshStandardMaterial({ color, transparent: true, opacity: 0.5 }),
  new THREE.MeshStandardMaterial({ color: 0x222222, emissive: 0x33ff88, emissiveIntensity: 1.5 }),
  new THREE.MeshStandardMaterial({ color, flatShading: true }),
];
materials.forEach((material, i) => {
  const ball = new THREE.Mesh(new THREE.SphereGeometry(0.7, 24, 16), material);
  ball.position.set((i % 5) * 2 - 4, i < 5 ? 0.7 : 2.6, i < 5 ? 1 : -1.5);
  ball.castShadow = true;
  scene.add(ball);
});
renderer.setAnimationLoop(() => renderer.render(scene, camera));
