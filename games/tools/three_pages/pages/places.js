// Shaders of a page that move the images of a material: each copy shows another part of
// them, with its own bumps, shine and glow, and looks into the surface through the depth in a normal map.
import * as THREE from "three";
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x30507a);
const camera = new THREE.PerspectiveCamera(40, 16 / 9, 0.1, 100);
camera.position.set(1.6, 0.6, 5.6);
camera.lookAt(0, 0, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);
const sun = new THREE.DirectionalLight(0xffffff, 3);
sun.position.set(-4, 3, 3);
scene.add(sun, new THREE.HemisphereLight(0x9ab8ff, 0x504030, 0.8));
const SIZE = 128;
// Four parts: a bowl, a ridge that leans up, one that leans to the right, and a flat one.
const heights = [(x, y) => -0.5 * Math.max(0, 1 - 9 * (x * x + y * y)), (x, y) => 0.25 * Math.max(0, 1 - 6 * Math.abs(y)), (x) => 0.25 * Math.max(0, 1 - 6 * Math.abs(x)), () => 0];
const picture = (pixel, isColor, flipY) => {
  const all = new Uint8Array(SIZE * SIZE * 4);
  for (let row = 0; row < SIZE; row++) for (let column = 0; column < SIZE; column++) {
    const [u, v] = [(column + 0.5) / SIZE, (row + 0.5) / SIZE];
    const part = (u < 0.5 ? 0 : 1) + (v < 0.5 ? 0 : 2);
    all.set(pixel(part, (u * 2) % 1 - 0.5, (v * 2) % 1 - 0.5), ((flipY ? SIZE - 1 - row : row) * SIZE + column) * 4);
  }
  const made = new THREE.DataTexture(all, SIZE, SIZE);
  if (isColor) made.colorSpace = THREE.SRGBColorSpace;
  Object.assign(made, { magFilter: THREE.LinearFilter, minFilter: THREE.LinearFilter, flipY, needsUpdate: true });
  return made;
};
const bumps = (flipY) => picture((part, x, y) => {
  const at = heights[part], step = 0.01;
  const way = new THREE.Vector3((at(x - step, y) - at(x + step, y)) / step, (at(x, y - step) - at(x, y + step)) / step, 1).normalize();
  return [way.x, way.y, way.z].map((one) => one * 127 + 128).concat(255 + Math.min(at(x, y), 0) * 510);
}, false, flipY);
const colors = [[220, 200, 170, 255], [200, 90, 60, 255], [80, 170, 90, 255], [90, 120, 220, 255]];
const maps = (flipY) => ({
  map: picture((part, x, y) => (x > 0.3 && y > 0.3 ? [20, 20, 20, 255] : colors[part]), true, flipY),
  roughnessMap: picture((part) => [0, [255, 60, 255, 90][part], 0, 255], false, flipY),
  emissiveMap: picture((part, x, y) => (part === 3 && Math.abs(x) + Math.abs(y) < 0.15 ? [255, 180, 40, 255] : [0, 0, 0, 255]), true, flipY),
});
// The key tells three.js that the deep one is another shader, because both functions read the same.
const moved = (material, deep) => Object.assign(material, { customProgramCacheKey: () => `moved ${deep}`, onBeforeCompile: (shader) => {
  shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute float part;\nvarying vec3 vEye;")
    .replace("#include <uv_vertex>", `#include <uv_vertex>
    vec2 cell = vec2(mod(part, 2.0), floor(part / 2.0));
    vMapUv = (vMapUv + cell) * 0.5;
    vNormalMapUv = (vNormalMapUv + cell) * 0.5;
    vRoughnessMapUv = (vRoughnessMapUv + cell) * 0.5;
    vEmissiveMapUv = (vEmissiveMapUv + cell) * 0.5;`)
    .replace("#include <project_vertex>", "#include <project_vertex>\nvEye = -mvPosition.xyz;");
  shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying vec3 vEye;");
  if (!deep) return;
  shader.fragmentShader = shader.fragmentShader
    .replace("#include <normal_fragment_maps>", THREE.ShaderChunk.normal_fragment_maps.split("vNormalMapUv").join("at"))
    .replace("#include <map_fragment>", `
    vec2 at = vMapUv;
    float layer = 0.0, sunk = 1.0 - texture2D(normalMap, at).a;
    for (int i = 0; i < 12; i++) {
      if (layer >= sunk) break;
      at -= normalize(vEye).xy * 0.01;
      layer += 1.0 / 12.0;
      sunk = 1.0 - texture2D(normalMap, at).a;
    }
    diffuseColor *= texture2D(map, at);
    diffuseColor.rgb *= 1.0 - layer * 0.8;`);
} });
const row = (y, material) => {
  const geometry = new THREE.PlaneGeometry();
  geometry.setAttribute("part", new THREE.InstancedBufferAttribute(new Float32Array([0, 1, 2, 3]), 1));
  const all = new THREE.InstancedMesh(geometry, material, 4);
  for (let i = 0; i < 4; i++) all.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i * 1.15 - 1.72, y, 0));
  scene.add(all);
};
const glow = { emissive: 0xffffff };
row(1.15, moved(new THREE.MeshStandardMaterial({ ...maps(true), ...glow, normalMap: bumps(true) })));
// Images that count from different sides, and bumps of half the strength.
row(0, moved(new THREE.MeshStandardMaterial({ ...maps(false), ...glow, normalMap: bumps(true), normalScale: new THREE.Vector2(0.5, 0.5) })));
row(-1.15, moved(new THREE.MeshStandardMaterial({ ...maps(true), ...glow, normalMap: bumps(false) }), true));
renderer.setAnimationLoop(() => renderer.render(scene, camera));
