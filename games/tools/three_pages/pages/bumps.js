// Normal maps in every position: flipped or not, with a shader of the page or without,
// beside a color image, and with strengths that differ across and down.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color(0x303840);
const camera = new THREE.PerspectiveCamera(40, innerWidth / innerHeight, 0.1, 50);
camera.position.set(0, 0, 8);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);
// From the top left, so that a dome is bright there and a dent at the bottom right.
const sun = new THREE.DirectionalLight(0xffffff, 3);
sun.position.set(-4, 6, 4);
scene.add(sun, new THREE.AmbientLight(0xffffff, 0.3));

function image(draw, flipY) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 128;
  const c = canvas.getContext("2d");
  const data = c.createImageData(128, 128);
  for (let y = 0; y < 128; y++) for (let x = 0; x < 128; x++) data.data.set([...draw(x / 64 - 1, 1 - y / 64), 255], (y * 128 + x) * 4);
  c.putImageData(data, 0, 0);
  const texture = new THREE.CanvasTexture(canvas);
  texture.flipY = flipY;
  return texture;
}
/** A dome above the middle and to the left, green up. */
const dome = (x, y) => {
  const [a, b] = [(x + 0.3) * 1.7, (y - 0.3) * 1.7];
  const high = 1 - a * a - b * b;
  const way = high > 0 ? [a, b, Math.sqrt(high)] : [0, 0, 1];
  return way.map((one) => (one + 1) * 127.5);
};
const half = (x, y) => (y > 0 ? [255, 180, 120] : [120, 180, 255]);

const kinds = [
  {}, { scale: [1, -1] }, { scale: [-1, 1] }, { scale: [1, 0.2] }, { map: true }, { shader: true },
];
[true, false].forEach((flipY, row) => kinds.forEach(({ scale = [1, 1], map, shader }, i) => {
  const material = new THREE.MeshStandardMaterial({ roughness: 0.8, normalMap: image(dome, flipY), normalScale: new THREE.Vector2(...scale) });
  if (map) {
    material.map = image(half, flipY);
    material.map.colorSpace = THREE.SRGBColorSpace;
  }
  if (shader) material.onBeforeCompile = (made) => {
    made.fragmentShader = made.fragmentShader.replace("#include <map_fragment>", "#include <map_fragment>\ndiffuseColor.rgb *= vec3( 0.7, 1.0, 0.7 );");
  };
  const plate = new THREE.Mesh(new THREE.PlaneGeometry(1.4, 1.4), material);
  plate.position.set(i * 1.6 - 4, 1 - row * 2, 0);
  scene.add(plate);
}));
renderer.setAnimationLoop(() => renderer.render(scene, camera));
