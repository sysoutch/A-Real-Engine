// Pictures that fade out, painted on a canvas: rings of light between circles that do not have the same middle, as
// games paint bullet holes, close, from afar and turned away.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x8a2a1c);
const camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 0, 8);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
renderer.toneMapping = THREE.ACESFilmicToneMapping;
document.body.appendChild(renderer.domElement);

const S = 128;
function dark(c, r) {
  const g = c.createRadialGradient(0, 0, 0, 0, 0, S * r);
  g.addColorStop(0, "rgba(4, 3, 4, 1)");
  g.addColorStop(0.8, "rgba(14, 11, 12, .96)");
  g.addColorStop(1, "rgba(14, 11, 12, 0)");
  c.fillStyle = g;
  c.beginPath();
  c.arc(0, 0, S * r, 0, Math.PI * 2);
  c.fill();
}
function ring(c, off) {
  const g = c.createRadialGradient(off, off, S * 0.09, 0, 0, S * 0.19);
  g.addColorStop(0, "rgba(255, 255, 255, 1)");
  g.addColorStop(0.5, "rgba(196, 200, 208, .95)");
  g.addColorStop(1, "rgba(120, 124, 130, 0)");
  c.fillStyle = g;
  c.beginPath();
  c.arc(0, 0, S * 0.19, 0, Math.PI * 2);
  c.fill();
}
// Three pictures in one, of which each thing shows a part.
const canvas = document.createElement("canvas");
canvas.width = S * 3;
canvas.height = S;
const pen = canvas.getContext("2d");
[0, -S * 0.03, -S * 0.08].forEach((off, i) => {
  pen.save();
  pen.translate(S * (i + 0.5), S / 2);
  ring(pen, off);
  dark(pen, 0.11);
  pen.restore();
});
const map = new THREE.CanvasTexture(canvas);
map.colorSpace = THREE.SRGBColorSpace;
map.anisotropy = 8;

function hole(part, x, y, size, turn = 0) {
  const shape = new THREE.PlaneGeometry(size, size);
  const { uv } = shape.attributes;
  for (let i = 0; i < uv.count; i++) uv.setX(i, (uv.getX(i) + part) / 3);
  const mesh = new THREE.Mesh(shape, new THREE.MeshBasicMaterial({ map, transparent: true, depthWrite: false }));
  mesh.position.set(x, y, 0);
  mesh.rotation.y = turn;
  scene.add(mesh);
}
[0, 1, 2].forEach((part) => {
  hole(part, part * 3.6 - 3.6, 1.2, 5);
  hole(part, part * 3.6 - 4.4, -1.6, 1.6);
  hole(part, part * 3.6 - 3.2, -1.6, 0.5);
  hole(part, part * 3.6 - 2.6, -1.6, 2.5, 1.1);
});
renderer.setAnimationLoop(() => renderer.render(scene, camera));
