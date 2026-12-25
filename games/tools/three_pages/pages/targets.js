// Pictures drawn into textures: a screen, a portal into another scene, one that
// was only drawn once and a clear one. Then a sky of six images, turned textures,
// things that show through others, and a second camera on top of the first.
import * as THREE from "three";

const size = 256;
/** An image with its name on it, so that a wrong side or turn shows. */
function sign(text, color, side = size) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = side;
  const c = canvas.getContext("2d");
  c.fillStyle = color;
  c.fillRect(0, 0, side, side);
  c.strokeStyle = "white";
  c.lineWidth = side / 20;
  c.strokeRect(side / 10, side / 10, side * 0.8, side * 0.8);
  c.fillStyle = "white";
  c.font = `bold ${side / 3}px Arial, sans-serif`;
  c.textAlign = "center";
  c.fillText(text, side / 2, side * 0.62);
  return canvas;
}
const textureOf = (canvas) => {
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
};

const scene = new THREE.Scene();
const sky = new THREE.CubeTexture([["+X", "#b0503c"], ["-X", "#3c7ab0"], ["+Y", "#5ea0d8"], ["-Y", "#56683c"], ["+Z", "#8a5cb0"], ["-Z", "#3a8a80"]].map(([text, color]) => sign(text, color)));
sky.colorSpace = THREE.SRGBColorSpace;
sky.needsUpdate = true;
scene.background = sky;
const camera = new THREE.PerspectiveCamera(55, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 2, 9);
camera.lookAt(0, 1.2, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);

const sun = new THREE.DirectionalLight(0xffffff, 2.2);
sun.position.set(3, 6, 5);
scene.add(sun, new THREE.AmbientLight(0xffffff, 0.8));
const ground = new THREE.Mesh(new THREE.BoxGeometry(12, 0.3, 6), new THREE.MeshLambertMaterial({ color: 0x9a8f7a }));
ground.position.y = -0.4;
const knot = new THREE.Mesh(new THREE.TorusKnotGeometry(0.4, 0.13, 100, 16), new THREE.MeshStandardMaterial({ color: 0xffb703, roughness: 0.5 }));
knot.position.set(0, 0.5, 1.5);
scene.add(ground, knot);

const show = (x, y, width, height, texture, more = {}) => {
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(width, height), new THREE.MeshBasicMaterial({ map: texture, ...more }));
  mesh.position.set(x, y, 0);
  scene.add(mesh);
  return mesh;
};

// The same scene from the side, on a screen that it does not show itself.
const screen = new THREE.WebGLRenderTarget(320, 200, { samples: 4 });
const board = show(-3.6, 2.6, 3.2, 2, screen.texture);
const side = new THREE.PerspectiveCamera(50, 1.6, 0.1, 50);
side.position.set(6, 2, 4);
side.lookAt(0, 0.8, 0.5);

// Another scene with its own light, background and lines.
const other = new THREE.Scene();
other.background = new THREE.Color(0x201035);
other.fog = new THREE.Fog(0x201035, 3, 9);
const lamp = new THREE.PointLight(0xff66cc, 30);
lamp.position.set(1, 2, 2);
other.add(lamp, new THREE.AmbientLight(0x8888ff, 0.6));
for (let i = 0; i < 5; i++) {
  const ball = new THREE.Mesh(new THREE.SphereGeometry(0.5, 32, 16), new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.6 }));
  ball.position.set(i % 2 ? 0.7 : -0.7, 0, -i * 1.3);
  other.add(ball);
}
other.add(new THREE.GridHelper(10, 10, 0xffffff, 0x8877aa).translateY(-0.6));
const inside = new THREE.PerspectiveCamera(50, 1, 0.1, 50);
inside.position.set(0, 0.8, 4);
const portal = new THREE.WebGLRenderTarget(256, 256, { samples: 4 });
const door = show(0, 2.6, 2, 2, portal.texture);
door.geometry = new THREE.CircleGeometry(1.1, 48);

// Once, with a thing that is gone afterwards, and nothing behind it.
const once = new THREE.WebGLRenderTarget(256, 256, { samples: 4 });
const gone = new THREE.Mesh(new THREE.ConeGeometry(1, 1.8, 6), new THREE.MeshNormalMaterial());
gone.rotation.x = 0.3;
const small = new THREE.OrthographicCamera(-1.4, 1.4, 1.4, -1.4, 0.1, 10);
small.position.z = 5;
renderer.setClearColor(0x000000, 0);
renderer.setRenderTarget(once);
const alone = new THREE.Scene().add(gone);
renderer.render(alone, small);
renderer.setRenderTarget(null);
alone.remove(gone);
show(3.3, 2.6, 2, 2, once.texture, { transparent: true });

// Turned textures.
[0, 0.4, Math.PI / 2].forEach((angle, i) => {
  const texture = textureOf(sign(["A", "B", "C"][i], "#264653"));
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.center.set(0.5, 0.5);
  texture.rotation = angle;
  if (i === 1) texture.repeat.set(1.5, 1.5);
  show(-4.4 + i * 1.3, 0.5, 1.1, 1.1, texture);
});

// Seen through the box in front of them, the green one last.
const box = new THREE.Mesh(new THREE.BoxGeometry(1.8, 1.3, 0.6), new THREE.MeshLambertMaterial({ color: 0x457b9d }));
box.position.set(3, 0.4, 0.8);
scene.add(box);
[[0xe63946, 2.7, 2], [0x2a9d8f, 3.2, 3]].forEach(([color, x, order]) => {
  const mark = show(x, 0.5, 0.7, 0.7, null, { color, depthTest: false, transparent: true });
  mark.renderOrder = order;
});

// What a player holds, from a camera of its own.
const hand = new THREE.Scene();
hand.add(new THREE.AmbientLight(0xffffff, 1.5));
const held = new THREE.Mesh(new THREE.BoxGeometry(0.3, 0.3, 3), new THREE.MeshLambertMaterial({ color: 0xd62828 }));
held.position.set(1.1, -0.9, -3);
held.rotation.y = 0.3;
hand.add(held);
const own = new THREE.PerspectiveCamera(40, innerWidth / innerHeight, 0.1, 20);

function animate() {
  requestAnimationFrame(animate);
  board.visible = false;
  renderer.setRenderTarget(screen);
  renderer.render(scene, side);
  board.visible = true;
  renderer.setRenderTarget(portal);
  renderer.render(other, inside);
  renderer.setRenderTarget(null);
  renderer.autoClear = true;
  renderer.render(scene, camera);
  renderer.autoClear = false;
  renderer.clearDepth();
  renderer.render(hand, own);
}
animate();
