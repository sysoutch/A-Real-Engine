// Copies, points, sprites, lines, images that the page draws, and bloom-free
// light that adds up.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x101522);
scene.fog = new THREE.FogExp2(0x101522, 0.03);
const camera = new THREE.PerspectiveCamera(55, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 4, 12);
camera.lookAt(0, 1.5, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.append(renderer.domElement);
const sun = new THREE.DirectionalLight(0xffffff, 2.5);
sun.position.set(3, 6, 4);
scene.add(sun, new THREE.AmbientLight(0x8899bb, 1.5));

const canvas = document.createElement("canvas");
canvas.width = canvas.height = 256;
const pen = canvas.getContext("2d");
pen.fillStyle = "#e8d8b0";
pen.fillRect(0, 0, 256, 256);
pen.fillStyle = "#b8452f";
for (let i = 0; i < 8; i++) for (let k = i % 2; k < 8; k += 2) pen.fillRect(k * 32, i * 32, 32, 32);
pen.fillStyle = "royalblue";
pen.beginPath();
pen.arc(64, 64, 48, 0, Math.PI * 2);
pen.fill();
pen.strokeStyle = "white";
pen.lineWidth = 8;
pen.strokeRect(12, 12, 232, 232);
const checks = new THREE.CanvasTexture(canvas);
checks.colorSpace = THREE.SRGBColorSpace;
const board = new THREE.Mesh(new THREE.BoxGeometry(2.6, 2.6, 2.6), new THREE.MeshStandardMaterial({ map: checks }));
board.position.set(-4.5, 1.6, 1);
board.rotation.y = 0.5;
scene.add(board);

const floor = checks.clone();
floor.wrapS = floor.wrapT = THREE.RepeatWrapping;
floor.repeat.set(5, 5);
floor.needsUpdate = true;
const ground = new THREE.Mesh(new THREE.PlaneGeometry(40, 40), new THREE.MeshLambertMaterial({ map: floor, color: 0x778899 }));
ground.rotation.x = -Math.PI / 2;
scene.add(ground);

const many = new THREE.InstancedMesh(new THREE.BoxGeometry(0.35, 0.35, 0.35), new THREE.MeshStandardMaterial({ roughness: 0.5 }), 200);
const at = new THREE.Object3D();
for (let i = 0; i < 200; i++) {
  const angle = i * 0.35;
  at.position.set(Math.cos(angle) * (1 + i * 0.008), 0.3 + i * 0.022, Math.sin(angle) * (1 + i * 0.008));
  at.rotation.set(0, angle, i * 0.1);
  at.updateMatrix();
  many.setMatrixAt(i, at.matrix);
  many.setColorAt(i, new THREE.Color().setHSL(i / 200, 0.8, 0.55));
}
many.position.x = 0.5;
scene.add(many);

const places = [];
for (let i = 0; i < 600; i++) places.push(Math.sin(i * 12.9) * 14, 1 + Math.abs(Math.sin(i * 4.7)) * 8, -6 + Math.sin(i * 7.3) * 5);
const stars = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(places, 3));
scene.add(new THREE.Points(stars, new THREE.PointsMaterial({ color: 0xffeebb, size: 0.12 })));

const glow = document.createElement("canvas");
glow.width = glow.height = 64;
const soft = glow.getContext("2d");
const fade = soft.createRadialGradient(32, 32, 0, 32, 32, 32);
fade.addColorStop(0, "rgba(255,255,255,1)");
fade.addColorStop(0.4, "rgba(255,160,60,0.6)");
fade.addColorStop(1, "rgba(255,80,0,0)");
soft.fillStyle = fade;
soft.fillRect(0, 0, 64, 64);
const light = new THREE.CanvasTexture(glow);
light.colorSpace = THREE.SRGBColorSpace;
for (let i = 0; i < 3; i++) {
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: light, blending: THREE.AdditiveBlending, depthWrite: false }));
  sprite.position.set(3.6 + i * 1.2, 1.2 + i, 2);
  sprite.scale.setScalar(2);
  scene.add(sprite);
}
const wave = new THREE.BufferGeometry().setFromPoints([...Array(80).keys()].map((i) => new THREE.Vector3(i * 0.15 - 6, 5.5 + Math.sin(i * 0.3) * 0.5, 0)));
scene.add(new THREE.Line(wave, new THREE.LineBasicMaterial({ color: 0x66ffcc })));

const data = new Uint8Array(4 * 4 * 4).map((_, i) => (i % 4 === 3 ? 255 : (i * 67) % 256));
const small = new THREE.DataTexture(data, 4, 4);
small.colorSpace = THREE.SRGBColorSpace;
small.needsUpdate = true;
const picture = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.MeshBasicMaterial({ map: small }));
picture.position.set(5.5, 5, -1);
scene.add(picture);
renderer.setAnimationLoop(() => renderer.render(scene, camera));
