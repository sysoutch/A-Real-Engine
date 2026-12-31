// The stencil buffer: rims that stay outside of what they surround, also through a
// wall and around glass, a hole that shows another room, and counting layers.
import * as THREE from "three";

const [WIDTH, HEIGHT] = [960, 540];
const renderer = new THREE.WebGLRenderer({ antialias: true, stencil: true });
renderer.setSize(WIDTH, HEIGHT);
document.body.append(renderer.domElement);
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x24303c);
const camera = new THREE.OrthographicCamera(-8, 8, 4.5, -4.5, 0.1, 50);
camera.position.z = 20;
scene.add(new THREE.AmbientLight(0xffffff, 1.5));
const sun = new THREE.DirectionalLight(0xffffff, 2);
sun.position.set(2, 3, 5);
scene.add(sun);

const MARK = { stencilWrite: true, stencilRef: 1, stencilZPass: THREE.ReplaceStencilOp };
const OUTSIDE = { stencilWrite: true, stencilRef: 1, stencilFunc: THREE.NotEqualStencilFunc };
function add(geometry, material, x, y, z = 0, order = 0) {
  const mesh = new THREE.Mesh(geometry, material);
  mesh.position.set(x, y, z);
  mesh.renderOrder = order;
  scene.add(mesh);
  return mesh;
}
const ball = new THREE.SphereGeometry(1, 40, 24);
const rim = (color, more = {}) => new THREE.MeshBasicMaterial({ color, side: THREE.BackSide, transparent: true, ...OUTSIDE, ...more });

// Solid, with a rim.
add(ball, new THREE.MeshStandardMaterial({ color: 0xe04030, ...MARK }), -6, 2.2);
add(ball, rim(0x40b0ff), -6, 2.2, 0, 4).scale.setScalar(1.15);
// Glass, with a rim that shows through everything.
const through = { depthTest: false, depthWrite: false, opacity: 0.55 };
add(ball, new THREE.MeshStandardMaterial({ color: 0x60e080, transparent: true, opacity: 0.4, depthWrite: false, ...MARK }), -2, 2.2, 0, 2);
add(ball, rim(0x40b0ff, through), -2, 2.2, 0, 9).scale.setScalar(1.15);
// Half behind a wall that is drawn first: there, all of it shows.
add(ball, new THREE.MeshStandardMaterial({ color: 0xe0c030, ...MARK }), 2, 2.2);
add(new THREE.BoxGeometry(1.4, 3, 0.4), new THREE.MeshStandardMaterial({ color: 0x808890 }), 3, 2.2, 3, -1);
add(ball, rim(0x40b0ff, through), 2, 2.2, 0, 9).scale.setScalar(1.15);
// Marked by a later change of the material.
const late = new THREE.MeshStandardMaterial({ color: 0xb060e0 });
add(ball, late, 6, 2.2);
add(ball, rim(0xffffff), 6, 2.2, 0, 4).scale.setScalar(1.15);

// A hole that nobody sees, and what only shows in it.
add(new THREE.CircleGeometry(1.6, 48), new THREE.MeshBasicMaterial({ colorWrite: true, color: 0x101418, ...MARK, stencilRef: 2 }), -5, -2.2, -4);
const inside = { stencilWrite: true, stencilRef: 2, stencilFunc: THREE.EqualStencilFunc };
for (let i = 0; i < 6; i++) add(new THREE.BoxGeometry(0.4, 5, 0.4), new THREE.MeshBasicMaterial({ color: 0xffa030, transparent: true, ...inside }), -7 + i * 0.8, -2.2, 0, 5);

// Each square counts one up. Where three lie on each other, a color shows.
const square = new THREE.PlaneGeometry(2, 2);
const counts = { stencilWrite: true, stencilZPass: THREE.IncrementStencilOp, transparent: true, opacity: 0.35, depthWrite: false };
[0, 0.7, 1.4].forEach((by, i) => add(square, new THREE.MeshBasicMaterial({ color: 0x4080ff, ...counts }), -0.5 + by, -2.6 + by * 0.6, 0, 1));
add(new THREE.PlaneGeometry(6, 4), new THREE.MeshBasicMaterial({ color: 0xffff40, transparent: true, depthTest: false, stencilWrite: true, stencilRef: 3, stencilFunc: THREE.EqualStencilFunc }), 0.5, -2.2, 1, 6);

// Only one bit counts.
add(square, new THREE.MeshBasicMaterial({ color: 0x206040, ...MARK, stencilRef: 6 }), 5, -2.2);
add(new THREE.PlaneGeometry(3, 1), new THREE.MeshBasicMaterial({ color: 0x80ffc0, transparent: true, depthTest: false, stencilWrite: true, stencilRef: 2, stencilFuncMask: 2, stencilFunc: THREE.EqualStencilFunc }), 5, -2.2, 1, 6);

let pictures = 0;
renderer.setAnimationLoop(() => {
  if (++pictures === 5) Object.assign(late, MARK);
  renderer.render(scene, camera);
});
