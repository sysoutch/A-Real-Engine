// Usual materials, and above them what shaders of a page can do: holes, a line
// around a box, waves, light that adds up, and a cut ball that shines by itself.
import * as THREE from "three";
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x30507a);
const camera = new THREE.PerspectiveCamera(40, 16 / 9, 0.1, 100);
camera.position.set(0, 2.2, 7);
camera.lookAt(0, 0.4, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);
renderer.shadowMap.enabled = true;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
const sun = new THREE.DirectionalLight(0xfff0d8, 3);
sun.position.set(3, 6, 4);
sun.castShadow = true;
scene.add(sun, new THREE.HemisphereLight(0x9ab8ff, 0x504030, 1));
const squares = new Uint8Array(8 * 8 * 4);
for (let i = 0; i < 64; i++) squares.set((i + (i >> 3)) % 2 ? [255, 200, 90, 255] : [60, 90, 160, 255], i * 4);
const map = new THREE.DataTexture(squares, 8, 8);
map.colorSpace = THREE.SRGBColorSpace;
map.needsUpdate = true;
const change = (material) => material;
const show = (geometry, material, x, y = 0.6, z = 0) => {
  const mesh = new THREE.Mesh(geometry, change(material));
  mesh.position.set(x, y, z);
  mesh.castShadow = mesh.receiveShadow = true;
  scene.add(mesh);
  return mesh;
};
const [ball, box] = [new THREE.SphereGeometry(0.6, 32, 16), new THREE.BoxGeometry()];
show(new THREE.BoxGeometry(12, 0.2, 6), new THREE.MeshStandardMaterial({ color: 0x8a9a78 }), 0, -0.1);
show(ball, new THREE.MeshStandardMaterial({ color: 0xd04030, roughness: 0.25 }), -3);
show(ball, new THREE.MeshStandardMaterial({ color: 0xffd070, roughness: 0.3, metalness: 1 }), -1.5);
show(box, new THREE.MeshStandardMaterial({ map }), 0).rotation.y = 0.6;
show(ball, new THREE.MeshBasicMaterial({ color: 0x50d0a0 }), 1.5);
show(ball, new THREE.MeshStandardMaterial({ color: 0x4080ff, transparent: true, opacity: 0.5 }), 3);
show(box, new THREE.MeshPhongMaterial({ color: 0xffffff, emissive: 0x802010 }), -2.2, 0.5, -1.8);
const copies = new THREE.InstancedMesh(new THREE.BoxGeometry(0.3, 0.3, 0.3), change(new THREE.MeshLambertMaterial()), 5);
for (let i = 0; i < 5; i++) {
  copies.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i * 0.8 - 1.6, 0.15, 1.5));
  copies.setColorAt(i, new THREE.Color().setHSL(i / 5, 0.8, 0.5));
}
scene.add(copies);
renderer.localClippingEnabled = true;
const own = (material, corners, pixels, uniforms = {}) => Object.assign(material, { onBeforeCompile: (shader) => {
  Object.assign(shader.uniforms, uniforms);
  for (const [from, to] of corners) shader.vertexShader = shader.vertexShader.replace(from, `${from}\n${to}`);
  for (const [from, to] of pixels) shader.fragmentShader = shader.fragmentShader.replace(from, `${from}\n${to}`);
} });
const spot = ["#include <common>", "varying vec3 vSpot;"];
const passed = [spot, ["#include <begin_vertex>", "vSpot = position;"]];
show(ball, own(new THREE.MeshStandardMaterial({ color: 0xffffff, side: THREE.DoubleSide }), passed,
  [spot, ["#include <map_fragment>", "if (fract(vSpot.y * 4.0) < 0.5) discard;"]]), -3, 2.2);
show(box, new THREE.MeshStandardMaterial({ color: 0xffa040 }), -1.5, 2);
show(box, own(new THREE.MeshBasicMaterial({ color: 0x101010, side: THREE.BackSide }),
  [["#include <begin_vertex>", "transformed += normalize(position) * 0.12;"]], []), -1.5, 2);
show(new THREE.PlaneGeometry(1.4, 1.4, 40, 40), own(new THREE.MeshStandardMaterial({ color: 0x40a0ff, side: THREE.DoubleSide }),
  [["#include <common>", "uniform float high;"], ["#include <begin_vertex>", "transformed.z += sin(position.x * 12.0) * high;"]], [], { high: { value: 0.1 } }), 0, 2.1);
const striped = new THREE.PlaneGeometry(1.2, 1.2, 1, 1);
striped.setAttribute("strength", new THREE.BufferAttribute(new Float32Array([0, 1, 0, 1]), 1));
show(striped, new THREE.ShaderMaterial({
  transparent: true, blending: THREE.AdditiveBlending, uniforms: { map: { value: map }, tint: { value: new THREE.Color(1, 0.4, 0.1) } },
  vertexShader: "attribute float strength; varying float vS; varying vec2 vUv; void main() { vS = strength; vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
  fragmentShader: "uniform sampler2D map; uniform vec3 tint; varying float vS; varying vec2 vUv; void main() { gl_FragColor = vec4(tint * texture2D(map, vUv).r, vS); }",
}), 1.5, 2);
show(ball, own(new THREE.MeshStandardMaterial({ color: 0xff60a0, side: THREE.DoubleSide, clippingPlanes: [new THREE.Plane(new THREE.Vector3(-0.5, -1, 0).normalize(), 3.2)] }),
  passed, [spot, ["vec3 totalEmissiveRadiance = emissive;", "totalEmissiveRadiance += vec3(0.0, step(0.9, fract(vSpot.x * 5.0)), 0.0);"]]), 3, 2.1);
renderer.setAnimationLoop(() => renderer.render(scene, camera));
