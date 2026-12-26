// Things that planes cut, masks, marks on a wall, a picture that begins behind a
// slanted plane, a split screen, and a small picture in a corner.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x9cc4dd);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
renderer.localClippingEnabled = true;
document.body.appendChild(renderer.domElement);
const sun = new THREE.DirectionalLight(0xffffff, 2.2);
sun.position.set(3, 6, 5);
scene.add(sun, new THREE.AmbientLight(0xffffff, 0.9));
const add = (shape, material, x, y, z = 0) => {
  const mesh = new THREE.Mesh(shape, material);
  mesh.position.set(x, y, z);
  scene.add(mesh);
  return mesh;
};
add(new THREE.BoxGeometry(12, 0.3, 6), new THREE.MeshLambertMaterial({ color: 0x9a8f7a }), 0, -1.2);

// A drink, cut at its level, in a clear glass.
const level = new THREE.Plane(new THREE.Vector3(0.25, -1, 0).normalize(), 0.3);
const drink = { color: 0xd9822b, side: THREE.DoubleSide, clippingPlanes: [level] };
add(new THREE.CylinderGeometry(0.6, 0.45, 1.6, 40), new THREE.MeshLambertMaterial(drink), -3, 0);
add(new THREE.CylinderGeometry(0.65, 0.5, 1.8, 40), new THREE.MeshLambertMaterial({ color: 0xffffff, transparent: true, opacity: 0.25 }), -3, 0);
// Only a wedge of a ball.
add(new THREE.SphereGeometry(0.8, 40, 24), new THREE.MeshStandardMaterial({
  color: 0x2a9d8f, side: THREE.DoubleSide,
  clippingPlanes: [new THREE.Plane(new THREE.Vector3(1, 0, 0), 1), new THREE.Plane(new THREE.Vector3(0, 1, 0.4).normalize(), 0.1)],
}), -1, 0);

// Black is clear, gray lets through.
const canvas = document.createElement("canvas");
canvas.width = canvas.height = 256;
const c = canvas.getContext("2d");
c.fillStyle = "black";
c.fillRect(0, 0, 256, 256);
c.fillStyle = "#808080";
c.beginPath();
c.arc(128, 128, 120, 0, Math.PI * 2);
c.fill();
c.fillStyle = "white";
c.fillRect(64, 64, 128, 128);
const mask = new THREE.CanvasTexture(canvas);
add(new THREE.PlaneGeometry(1.6, 1.6), new THREE.MeshBasicMaterial({ color: 0xe63946, alphaMap: mask, transparent: true }), 1, 0);

// A mark in the very same place as the wall.
add(new THREE.PlaneGeometry(1.6, 1.8), new THREE.MeshBasicMaterial({ color: 0xf1faee }), 3, 0);
add(new THREE.CircleGeometry(0.6, 40), new THREE.MeshBasicMaterial({
  color: 0x1d3557, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4,
}), 3, 0);

const eye = (x, y, z, aspect) => {
  const camera = new THREE.PerspectiveCamera(50, aspect, 0.1, 60);
  camera.position.set(x, y, z);
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld();
  return camera;
};
const [w, h] = [innerWidth, innerHeight];
const upper = eye(0, 1, 5, w / (h / 2));
const left = eye(-3, 2, 5, w / 2 / (h / 2));
// This one begins at a plane that stands at a slant.
const right = eye(0, 1, 6, w / 2 / (h / 2));
const plane = new THREE.Plane(new THREE.Vector3(1, 0, -0.6).normalize(), 0.6).applyMatrix4(right.matrixWorldInverse);
const P = right.projectionMatrix.elements;
const cut = new THREE.Vector4(plane.normal.x, plane.normal.y, plane.normal.z, plane.constant);
const q = new THREE.Vector4((Math.sign(cut.x) + P[8]) / P[0], (Math.sign(cut.y) + P[9]) / P[5], -1, (1 + P[10]) / P[14]);
cut.multiplyScalar(2 / cut.dot(q));
[P[2], P[6], P[10], P[14]] = [cut.x, cut.y, cut.z + 1, cut.w];
right.projectionMatrixInverse.copy(right.projectionMatrix).invert();
const above = eye(0, 8, 0.1, 1);

const draw = (camera, x, y, width, height) => {
  renderer.setViewport(x, y, width, height);
  renderer.setScissor(x, y, width, height);
  renderer.render(scene, camera);
};
renderer.setScissorTest(true);
renderer.setAnimationLoop(() => {
  draw(upper, 0, h / 2, w, h / 2);
  draw(left, 0, 0, w / 2, h / 2);
  draw(right, w / 2, 0, w / 2, h / 2);
  draw(above, w - 150, h - 150, 140, 140);
});
