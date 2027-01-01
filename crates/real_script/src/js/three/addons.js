// What pages import from "three/addons/…". All of it is in this one file, so
// that every address of an addon leads here.
import { Box3, Color, Euler, MathUtils, Matrix4, Plane, Quaternion, Sphere, Spherical, Vector2, Vector3 } from "./math.js";
import {
  BackSide, Bone, BufferAttribute, BufferGeometry, DoubleSide, EventDispatcher, Group,
  InterpolateDiscrete, InterpolateLinear, Mesh, MeshBasicMaterial, MeshStandardMaterial, Object3D, PointLight, Raycaster,
  RepeatWrapping, Scene, Skeleton, SkinnedMesh, Texture,
} from "./core.js";
import { BoxGeometry } from "./shapes.js";
import { AnimationClip, QuaternionKeyframeTrack, VectorKeyframeTrack } from "./animation.js";
import { LightLoader, Loader, ShaderMaterial } from "./loaders.js";
import { hint, page } from "./page.js";

const { window, document } = page.names;

// --------------------------------------------------------------------- models

/** Names in movements separate their parts with points, so they cannot have any. */
const cleaned = (name) => name.replace(/\s/g, "_").replace(/[[\].:/]/g, "");

function shapeOf(name) {
  const part = (number) => $engine.pull("mesh", name, number);
  const geometry = new BufferGeometry();
  const set = (label, array, size) => { if (array.length) geometry.setAttribute(label, new BufferAttribute(array, size)); };
  set("position", part(0), 3);
  set("normal", part(1), 3);
  set("uv", part(2), 2);
  set("color", part(3), 4);
  geometry.setIndex(new BufferAttribute(part(4), 1));
  const binds = part(7);
  if (binds.length) {
    set("skinIndex", part(5), 4);
    set("skinWeight", part(6), 4);
  }
  return { geometry, binds };
}

function materialOf(label, about) {
  const image = (file, colorSpace = "") => {
    if (!file) return null;
    const texture = new Texture({ file, complete: true });
    Object.assign(texture, { flipY: false, wrapS: RepeatWrapping, wrapT: RepeatWrapping, colorSpace, name: file });
    texture.needsUpdate = true;
    return texture;
  };
  const material = about.plain ? new MeshBasicMaterial() : new MeshStandardMaterial();
  // Names of materials are "model.glb#name" in the engine.
  material.name = label.slice(label.lastIndexOf("#") + 1);
  material.color.setRGB(about.color.x, about.color.y, about.color.z);
  Object.assign(material, {
    opacity: about.opacity, transparent: about.blend === true, alphaTest: about.holes, map: image(about.map, "srgb"),
  });
  if (about.both_sides) material.side = DoubleSide;
  if (about.plain) return material;
  const surface = image(about.surface);
  Object.assign(material, {
    metalness: about.metal, roughness: about.rough, normalMap: image(about.bumps), emissiveMap: image(about.glow_map, "srgb"),
    aoMap: surface, roughnessMap: surface, metalnessMap: surface,
  });
  // Models count places on images from the top, but the directions in them still point up.
  material.normalScale.y *= -1;
  material.emissive.setRGB(about.glow.x, about.glow.y, about.glow.z);
  return material;
}

function clipOf(about, names) {
  const tracks = about.nodes.flatMap((node, at) => ["position", "quaternion", "scale"].flatMap((label, part) => {
    const all = $engine.pull("clip", about.file, at * 3 + part);
    if (!all.length || !names.has(node)) return [];
    const [way, count] = all;
    const Track = part === 1 ? QuaternionKeyframeTrack : VectorKeyframeTrack;
    const times = all.subarray(2, 2 + count);
    // 3 is the kind of curve that brings its own slopes, as models have them.
    return [new Track(`${names.get(node)}.${label}`, times, all.subarray(2 + count), [InterpolateDiscrete, InterpolateLinear, 3][way])];
  }));
  return new AnimationClip(about.name, about.duration, tracks);
}

function sceneOf(about) {
  const materials = {};
  for (const [label, one] of Object.entries(about.materials)) materials[label] = materialOf(label, one);
  const isBone = new Set(about.parts.flatMap((part) => part.bones ?? []));
  const names = new Map();
  const taken = new Set();
  const skins = [];
  const objects = about.parts.map((part, at) => {
    let object;
    if (part.mesh) {
      const { geometry, binds } = shapeOf(part.mesh);
      const material = materials[part.material] ?? new MeshStandardMaterial();
      if (geometry.attributes.color) material.vertexColors = true;
      object = part.bones ? new SkinnedMesh(geometry, material) : new Mesh(geometry, material);
      object.castShadow = object.receiveShadow = false;
      if (part.bones) skins.push({ object, bones: part.bones, binds });
    } else {
      object = isBone.has(part.name) ? new Bone() : at === 0 ? new Group() : new Object3D();
    }
    let name = at === 0 ? "Scene" : cleaned(part.name);
    for (let more = 1; taken.has(name); more++) name = `${cleaned(part.name)}_${more}`;
    taken.add(name);
    if (!names.has(part.name)) names.set(part.name, name);
    object.name = name;
    new Matrix4().fromArray(part.matrix).decompose(object.position, object.quaternion, object.scale);
    return object;
  });
  about.parts.forEach((part, at) => { if (part.parent !== undefined) objects[part.parent].add(objects[at]); });
  const [scene] = objects;
  scene.updateMatrixWorld(true);
  for (const { object, bones, binds } of skins) {
    const all = bones.map((name) => scene.getObjectByName(names.get(name)) ?? new Bone());
    const inverses = all.map((_, i) => new Matrix4().fromArray(binds, i * 16));
    object.bind(new Skeleton(all, inverses), new Matrix4());
    object.normalizeSkinWeights();
  }
  const animations = about.clips.map((clip) => clipOf(clip, names));
  return { scene, scenes: [scene], animations, cameras: [], asset: { version: "2.0" }, userData: {}, parser: { json: {}, getDependency: async () => null } };
}

export class GLTFLoader extends Loader {
  load(url, onLoad, _, onError) { this._fetch(url, (file) => ["model", { file }], sceneOf, onLoad, onError); }
  setDRACOLoader() { return this; }
  setKTX2Loader() { return this; }
  setMeshoptDecoder() { return this; }
  register() { return this; }
  parse(_, __, ___, onError) { onError?.(new Error("models can only be loaded by their name in the project")); }
}
/** What unpacks models. The engine does that when it reads them. */
class Unpacker extends Loader {
  setDecoderPath() { return this; }
  setDecoderConfig() { return this; }
  setTranscoderPath() { return this; }
  detectSupport() { return this; }
  setWorkerLimit() { return this; }
  preload() { return this; }
  dispose() { return this; }
}
export class DRACOLoader extends Unpacker {}
export class KTX2Loader extends Unpacker {}
export const MeshoptDecoder = { ready: Promise.resolve(), supported: true };
/** Other kinds of models have to become .glb files first. */
class OtherModel extends Loader {
  load(url, _, __, onError) {
    const error = new Error(`\`${url}\` cannot be loaded. The engine reads .glb and .gltf, and Blender can save those`);
    if (onError) onError(error);
    else console.error(error.message);
  }
  setMaterials() { return this; }
}
export class FBXLoader extends OtherModel {}
export class OBJLoader extends OtherModel {}
export class MTLLoader extends OtherModel {}
export class STLLoader extends OtherModel {}
export class PLYLoader extends OtherModel {}
export class ColladaLoader extends OtherModel {}
export class RGBELoader extends LightLoader {}
export class HDRLoader extends LightLoader {}
export class EXRLoader extends LightLoader {}
export class UltraHDRLoader extends LightLoader {}
export class HDRCubeTextureLoader extends LightLoader {}

/** A copy of a character with bones of its own. `SkeletonUtils.clone` */
export function clone(source) {
  const [found, copy] = [new Map(), source.clone()];
  const both = (a, b) => {
    found.set(a, b);
    a.children.forEach((child, i) => both(child, b.children[i]));
  };
  both(source, copy);
  source.traverse((object) => {
    if (!object.isSkinnedMesh) return;
    const { skeleton, bindMatrix } = object;
    found.get(object).bind(new Skeleton(skeleton.bones.map((bone) => found.get(bone) ?? bone), skeleton.boneInverses), bindMatrix);
  });
  return copy;
}

// --------------------------------------------------------------------- shapes

export function mergeAttributes(attributes) {
  const [{ itemSize, normalized, array }] = attributes;
  const all = new array.constructor(attributes.reduce((sum, one) => sum + one.array.length, 0));
  let at = 0;
  for (const one of attributes) {
    all.set(one.array, at);
    at += one.array.length;
  }
  return new BufferAttribute(all, itemSize, normalized);
}

export function mergeGeometries(geometries, useGroups = false) {
  const merged = new BufferGeometry();
  const [first] = geometries;
  const names = Object.keys(first.attributes);
  for (const [at, geometry] of geometries.entries()) {
    const same = names.length === Object.keys(geometry.attributes).length && names.every((name) => geometry.attributes[name]);
    if (!same || !geometry.index !== !first.index) {
      console.error(`mergeGeometries: the shape with index ${at} has other attributes than the first, or only one of them an index`);
      return null;
    }
  }
  let start = 0;
  if (useGroups) {
    geometries.forEach((geometry, i) => {
      const { count } = geometry.index ?? geometry.attributes.position;
      merged.addGroup(start, count, i);
      start += count;
    });
  }
  if (first.index) {
    let points = 0;
    const all = [];
    for (const { index, attributes } of geometries) {
      for (let i = 0; i < index.count; i++) all.push(index.getX(i) + points);
      points += attributes.position.count;
    }
    merged.setIndex(all);
  }
  names.forEach((name) => merged.setAttribute(name, mergeAttributes(geometries.map((one) => one.attributes[name]))));
  return merged;
}
export { mergeGeometries as mergeBufferGeometries };

const isPlain = (one) => one.isBufferAttribute && !one.normalized;
/** What `mergeVertices` returns, or nothing if JavaScript has to do it. */
function weldQuickly(geometry, names, total, tolerance) {
  const { index, attributes: { position } } = geometry, { count } = position;
  const parts = names.map((name) => geometry.attributes[name]);
  if (index && !isPlain(index)) return null;
  if (!parts.every((one) => isPlain(one) && one.count >= count && one.array instanceof Float32Array)) return null;
  const [corners, first] = [new Uint32Array(total), new Uint32Array(count)];
  const found = $engine.shapes("weld", [corners, first, index?.array ?? null, ...parts.map((one) => one.array)], [total, count, tolerance, ...parts.map((one) => one.itemSize)]);
  if (!found) return null;
  const [left] = found, merged = geometry.clone();
  names.forEach((name, i) => {
    const { array, itemSize } = parts[i], all = new Float32Array(left * itemSize);
    $engine.shapes("pick", [all, array, first], [left, itemSize, array.BYTES_PER_ELEMENT]);
    merged.setAttribute(name, new BufferAttribute(all, itemSize));
  });
  return merged.setIndex(new BufferAttribute(left > 65535 ? corners : new Uint16Array(corners), 1));
}

export function mergeVertices(geometry, tolerance = 1e-4) {
  const names = Object.keys(geometry.attributes);
  const { index, attributes: { position } } = geometry;
  const total = index ? index.count : position.count;
  const quick = weldQuickly(geometry, names, total, tolerance);
  if (quick) return quick;
  const [known, kept, corners] = [new Map(), [], []];
  for (let i = 0; i < total; i++) {
    const from = index ? index.getX(i) : i;
    const key = names.map((name) => {
      const one = geometry.attributes[name];
      return [...Array(one.itemSize).keys()].map((k) => Math.round(one.getComponent(from, k) / tolerance)).join();
    }).join("|");
    if (!known.has(key)) {
      known.set(key, kept.length);
      kept.push(from);
    }
    corners.push(known.get(key));
  }
  const merged = geometry.clone();
  for (const name of names) {
    const { array, itemSize, normalized } = geometry.attributes[name];
    const all = new array.constructor(kept.length * itemSize);
    kept.forEach((from, i) => { for (let k = 0; k < itemSize; k++) all[i * itemSize + k] = array[from * itemSize + k]; });
    merged.setAttribute(name, new BufferAttribute(all, itemSize, normalized));
  }
  return merged.setIndex(corners);
}

export function toCreasedNormals(geometry, angle = Math.PI / 3) {
  const flat = geometry.toNonIndexed();
  const { position } = flat.attributes;
  const [faces, near] = [[], new Map()];
  const [a, b, c] = [new Vector3(), new Vector3(), new Vector3()];
  const key = (i) => [position.getX(i), position.getY(i), position.getZ(i)].map((v) => Math.round(v * 1e4)).join();
  for (let i = 0; i < position.count; i += 3) {
    [a, b, c].forEach((v, k) => v.fromBufferAttribute(position, i + k));
    const normal = c.clone().sub(b).cross(a.clone().sub(b)).normalize();
    faces.push(normal);
    for (let k = 0; k < 3; k++) near.set(key(i + k), [...(near.get(key(i + k)) ?? []), normal]);
  }
  const all = new Float32Array(position.count * 3);
  for (let i = 0; i < position.count; i++) {
    const own = faces[Math.floor(i / 3)];
    const sum = new Vector3();
    near.get(key(i)).forEach((other) => { if (own.dot(other) > Math.cos(angle)) sum.add(other); });
    sum.normalize().toArray(all, i * 3);
  }
  flat.setAttribute("normal", new BufferAttribute(all, 3));
  return flat;
}

export class RoundedBoxGeometry extends BoxGeometry {
  constructor(width = 1, height = 1, depth = 1, segments = 2, radius = 0.1) {
    const steps = segments * 2 + 1;
    super(1, 1, 1, steps, steps, steps);
    radius = Math.min(width / 2, height / 2, depth / 2, radius);
    const { position, normal } = this.attributes;
    const [inner, point, way] = [new Vector3(width, height, depth).divideScalar(2).subScalar(radius), new Vector3(), new Vector3()];
    for (let i = 0; i < position.count; i++) {
      point.fromBufferAttribute(position, i);
      way.copy(point).normalize();
      normal.setXYZ(i, way.x, way.y, way.z);
      const corner = (name) => inner[name] * Math.sign(point[name]) + way[name] * radius;
      position.setXYZ(i, corner("x"), corner("y"), corner("z"));
    }
  }
}

// ------------------------------------------------------------------- controls

export class Controls extends EventDispatcher {
  constructor(object, domElement = null) {
    super();
    Object.assign(this, { object, domElement, enabled: true, state: -1, keys: {}, mouseButtons: { LEFT: 0, MIDDLE: 1, RIGHT: 2 }, touches: { ONE: 0, TWO: 2 } });
    this._heard = [];
    if (domElement) this.connect(domElement);
  }
  /** Listens until `dispose`. */
  _on(target, type, listener) {
    target.addEventListener(type, listener);
    this._heard.push([target, type, listener]);
  }
  connect(element) {
    this.domElement = element;
    this._heard ??= [];
    this._listen?.(element);
  }
  disconnect() {
    this._heard.forEach(([target, type, listener]) => target.removeEventListener(type, listener));
    this._heard = [];
  }
  dispose() { this.disconnect(); }
  update() {}
}

const [ROTATE, DOLLY, PAN] = [0, 1, 2];
export const MOUSE = { LEFT: 0, MIDDLE: 1, RIGHT: 2, ROTATE, DOLLY, PAN };
export const TOUCH = { ROTATE: 0, PAN: 1, DOLLY_PAN: 2, DOLLY_ROTATE: 3 };

/** Turns the camera around a place, with mouse and fingers. */
export class OrbitControls extends Controls {
  constructor(object, domElement) {
    super(object, null);
    Object.assign(this, {
      target: new Vector3(), cursor: new Vector3(), minDistance: 0, maxDistance: Infinity, minZoom: 0, maxZoom: Infinity,
      minTargetRadius: 0, maxTargetRadius: Infinity, minPolarAngle: 0, maxPolarAngle: Math.PI, minAzimuthAngle: -Infinity,
      maxAzimuthAngle: Infinity, enableDamping: false, dampingFactor: 0.05, enableZoom: true, zoomSpeed: 1, enableRotate: true,
      rotateSpeed: 1, enablePan: true, panSpeed: 1, screenSpacePanning: true, keyPanSpeed: 7, zoomToCursor: false,
      autoRotate: false, autoRotateSpeed: 2, mouseButtons: { LEFT: ROTATE, MIDDLE: DOLLY, RIGHT: PAN },
      touches: { ONE: TOUCH.ROTATE, TWO: TOUCH.DOLLY_PAN },
      keys: { LEFT: "ArrowLeft", UP: "ArrowUp", RIGHT: "ArrowRight", BOTTOM: "ArrowDown" },
    });
    this._now = new Spherical();
    this._turn = new Spherical(0, 0, 0);
    this._shift = new Vector3();
    this._scale = 1;
    this._fingers = new Map();
    this._was = { position: new Vector3(Infinity), quaternion: new Quaternion(), zoom: 0 };
    this.saveState();
    if (domElement) this.connect(domElement);
    this.update();
  }
  _listen(element) {
    let way = null;
    const at = new Vector2();
    this._on(element, "contextmenu", (event) => event.preventDefault());
    this._on(element, "pointerdown", (event) => {
      if (!this.enabled) return;
      if (event.pointerType === "touch") {
        this._fingers.set(event.pointerId, new Vector2(event.clientX, event.clientY));
        this._apart = null;
      } else {
        way = this.mouseButtons[["LEFT", "MIDDLE", "RIGHT"][event.button]] ?? null;
        const other = event.ctrlKey || event.metaKey || event.shiftKey;
        if (other && way !== DOLLY && way !== null) way = way === ROTATE ? PAN : ROTATE;
        at.set(event.clientX, event.clientY);
      }
      this.dispatchEvent({ type: "start" });
    });
    this._on(document, "pointermove", (event) => {
      if (!this.enabled) return;
      if (event.pointerType === "touch") return this._finger(event);
      if (way === null) return;
      const [x, y] = [event.clientX - at.x, event.clientY - at.y];
      at.set(event.clientX, event.clientY);
      if (way === ROTATE) this._rotate(x, y);
      else if (way === PAN) this._pan(x, y);
      else this._dolly(0.95 ** (y * 0.05 * this.zoomSpeed * -1));
      this.update();
    });
    const end = (event) => {
      if (event.pointerType === "touch") {
        if (!this._fingers.delete(event.pointerId)) return;
        this._apart = null;
      } else {
        if (way === null) return;
        way = null;
      }
      this.dispatchEvent({ type: "end" });
    };
    this._on(document, "pointerup", end);
    this._on(document, "pointercancel", end);
    this._on(element, "wheel", (event) => {
      if (!this.enabled || !this.enableZoom || way !== null) return;
      event.preventDefault();
      this.dispatchEvent({ type: "start" });
      const step = 0.95 ** (this.zoomSpeed * Math.abs(event.deltaY * 0.01));
      this._dolly(event.deltaY > 0 ? step : 1 / step);
      this.update();
      this.dispatchEvent({ type: "end" });
    });
  }
  listenToKeyEvents(element) {
    this._on(element, "keydown", (event) => {
      if (!this.enabled) return;
      const s = this.keyPanSpeed;
      const step = { [this.keys.UP]: [0, s], [this.keys.BOTTOM]: [0, -s], [this.keys.LEFT]: [s, 0], [this.keys.RIGHT]: [-s, 0] }[event.code];
      if (!step) return;
      this._pan(...step);
      this.update();
    });
  }
  stopListenToKeyEvents() {}
  _finger(event) {
    const own = this._fingers.get(event.pointerId);
    if (!own) return;
    const [x, y] = [event.clientX - own.x, event.clientY - own.y];
    own.set(event.clientX, event.clientY);
    if (this._fingers.size === 1) {
      if (this.touches.ONE === TOUCH.PAN) this._pan(x, y);
      else this._rotate(x, y);
    } else {
      const [a, b] = [...this._fingers.values()];
      const apart = a.distanceTo(b);
      if (this._apart && this.enableZoom) this._dolly((apart / this._apart) ** this.zoomSpeed);
      this._apart = apart;
      // Both fingers move it, each by half.
      if (this.touches.TWO === TOUCH.DOLLY_ROTATE) this._rotate(x / 2, y / 2);
      else this._pan(x / 2, y / 2);
    }
    this.update();
  }
  _rotate(x, y) {
    if (!this.enableRotate) return;
    const speed = ((Math.PI * 2) / this.domElement.clientHeight) * this.rotateSpeed;
    this._turn.theta -= x * speed;
    this._turn.phi -= y * speed;
  }
  rotateLeft(angle) { this._turn.theta -= angle; }
  rotateUp(angle) { this._turn.phi -= angle; }
  _pan(x, y) {
    if (!this.enablePan) return;
    const { object } = this;
    const height = this.domElement.clientHeight;
    const [right, up] = [new Vector3().setFromMatrixColumn(object.matrix, 0), new Vector3().setFromMatrixColumn(object.matrix, 1)];
    if (!this.screenSpacePanning) up.crossVectors(object.up, right);
    const far = object.isPerspectiveCamera
      ? 2 * object.position.distanceTo(this.target) * Math.tan((object.fov / 2) * MathUtils.DEG2RAD)
      : (object.top - object.bottom) / object.zoom;
    const step = (far / height) * this.panSpeed;
    this._shift.addScaledVector(right, -x * step).addScaledVector(up, y * step);
  }
  /** More than 1 goes closer. */
  _dolly(by) {
    if (!this.enableZoom) return;
    if (this.object.isPerspectiveCamera) {
      this._scale /= by;
      return;
    }
    this.object.zoom = MathUtils.clamp(this.object.zoom * by, this.minZoom, this.maxZoom);
    this.object.updateProjectionMatrix();
  }
  dollyIn(by = 1.05) { this._dolly(by); }
  dollyOut(by = 1.05) { this._dolly(1 / by); }
  getPolarAngle() { return this._now.phi; }
  getAzimuthalAngle() { return this._now.theta; }
  getDistance() { return this.object.position.distanceTo(this.target); }
  saveState() { this._saved = [this.target.clone(), this.object.position.clone(), this.object.zoom]; }
  reset() {
    const [target, position, zoom] = this._saved;
    this.target.copy(target);
    this.object.position.copy(position);
    this.object.zoom = zoom;
    this.object.updateProjectionMatrix();
    this.dispatchEvent({ type: "change" });
    this.update();
  }
  update(delta = null) {
    const { object, target, _now: now, _turn: turned, _shift: shift } = this;
    // Everything is worked out as if up was Y.
    const upright = new Quaternion().setFromUnitVectors(object.up, new Vector3(0, 1, 0));
    const offset = object.position.clone().sub(target).applyQuaternion(upright);
    now.setFromVector3(offset);
    if (this.autoRotate && !this._fingers.size) turned.theta -= ((Math.PI * 2) / 60) * this.autoRotateSpeed * (delta ?? 1 / 60);
    const share = this.enableDamping ? this.dampingFactor : 1;
    now.theta += turned.theta * share;
    now.phi += turned.phi * share;
    let [low, high] = [this.minAzimuthAngle, this.maxAzimuthAngle];
    if (Number.isFinite(low) && Number.isFinite(high)) {
      const whole = Math.PI * 2;
      if (low < -Math.PI) low += whole;
      if (high < -Math.PI) high += whole;
      if (low > Math.PI) low -= whole;
      if (high > Math.PI) high -= whole;
      if (low <= high) now.theta = MathUtils.clamp(now.theta, low, high);
      else now.theta = now.theta > (low + high) / 2 ? Math.max(low, now.theta) : Math.min(high, now.theta);
    }
    now.phi = MathUtils.clamp(now.phi, this.minPolarAngle, this.maxPolarAngle);
    now.makeSafe();
    target.addScaledVector(shift, share);
    target.sub(this.cursor).clampLength(this.minTargetRadius, this.maxTargetRadius).add(this.cursor);
    now.radius = MathUtils.clamp(now.radius * this._scale, this.minDistance, this.maxDistance);
    offset.setFromSpherical(now).applyQuaternion(upright.invert());
    object.position.copy(target).add(offset);
    object.lookAt(target);
    if (this.enableDamping) {
      turned.theta *= 1 - this.dampingFactor;
      turned.phi *= 1 - this.dampingFactor;
      shift.multiplyScalar(1 - this.dampingFactor);
    } else {
      turned.set(0, 0, 0);
      shift.set(0, 0, 0);
    }
    this._scale = 1;
    const { _was: was } = this;
    const moved = was.position.distanceToSquared(object.position) > 1e-6 || 8 * (1 - was.quaternion.dot(object.quaternion)) > 1e-6 || was.zoom !== object.zoom;
    if (!moved) return false;
    was.position.copy(object.position);
    was.quaternion.copy(object.quaternion);
    was.zoom = object.zoom;
    this.dispatchEvent({ type: "change" });
    return true;
  }
}
export class MapControls extends OrbitControls {
  constructor(object, domElement) {
    super(object, domElement);
    this.screenSpacePanning = false;
    this.mouseButtons = { LEFT: PAN, MIDDLE: DOLLY, RIGHT: ROTATE };
    this.touches = { ONE: TOUCH.PAN, TWO: TOUCH.DOLLY_ROTATE };
  }
}
export class TrackballControls extends OrbitControls {
  constructor(object, domElement) {
    super(object, domElement);
    this.enableDamping = true;
    this.dampingFactor = 0.2;
  }
  handleResize() {}
}
export class ArcballControls extends OrbitControls {
  setGizmosVisible() {}
}

/** The mouse looks around while the page holds it. */
export class PointerLockControls extends Controls {
  constructor(camera, domElement) {
    super(camera, null);
    Object.assign(this, { isLocked: false, minPolarAngle: 0, maxPolarAngle: Math.PI, pointerSpeed: 1 });
    if (domElement) this.connect(domElement);
  }
  _listen(element) {
    const { document } = page.names;
    this._on(document, "mousemove", (event) => {
      if (!this.isLocked || !this.enabled) return;
      const look = new Euler(0, 0, 0, "YXZ").setFromQuaternion(this.object.quaternion);
      look.y -= event.movementX * 0.002 * this.pointerSpeed;
      look.x -= event.movementY * 0.002 * this.pointerSpeed;
      look.x = MathUtils.clamp(look.x, Math.PI / 2 - this.maxPolarAngle, Math.PI / 2 - this.minPolarAngle);
      this.object.quaternion.setFromEuler(look);
      this.dispatchEvent({ type: "change" });
    });
    this._on(document, "pointerlockchange", () => {
      const now = document.pointerLockElement === element;
      if (now === this.isLocked) return;
      this.isLocked = now;
      this.dispatchEvent({ type: now ? "lock" : "unlock" });
    });
  }
  getObject() { return this.object; }
  getDirection(to) { return to.set(0, 0, -1).applyQuaternion(this.object.quaternion); }
  moveForward(distance) {
    const ahead = new Vector3().setFromMatrixColumn(this.object.matrix, 0);
    this.object.position.addScaledVector(ahead.crossVectors(this.object.up, ahead), distance);
  }
  moveRight(distance) { this.object.position.addScaledVector(new Vector3().setFromMatrixColumn(this.object.matrix, 0), distance); }
  lock() { this.domElement.requestPointerLock(); }
  unlock() { document.exitPointerLock(); }
}

/** Flies with WASD, R and F, and turns with the mouse. */
export class FlyControls extends Controls {
  constructor(object, domElement) {
    super(object, null);
    Object.assign(this, { movementSpeed: 1, rollSpeed: 0.005, dragToLook: false, autoForward: false });
    this._held = new Set();
    this._look = new Vector2();
    if (domElement) this.connect(domElement);
  }
  _listen(element) {
    let down = false;
    this._on(window, "keydown", (event) => this._held.add(event.code));
    this._on(window, "keyup", (event) => this._held.delete(event.code));
    this._on(element, "pointerdown", () => { down = true; });
    this._on(document, "pointerup", () => {
      down = false;
      if (this.dragToLook) this._look.set(0, 0);
    });
    this._on(document, "pointermove", (event) => {
      if (this.dragToLook && !down) return;
      this._look.set((event.clientX / element.clientWidth) * 2 - 1, (event.clientY / element.clientHeight) * 2 - 1);
    });
  }
  _way(more, less) { return Number(this._held.has(more)) - Number(this._held.has(less)); }
  update(delta) {
    if (!this.enabled) return;
    const { object } = this;
    const step = delta * this.movementSpeed;
    object.translateX(this._way("KeyD", "KeyA") * step);
    object.translateY(this._way("KeyR", "KeyF") * step);
    object.translateZ((this._way("KeyS", "KeyW") - (this.autoForward ? 1 : 0)) * step);
    const turn = delta * this.rollSpeed;
    object.quaternion.multiply(new Quaternion(-this._look.y * turn, -this._look.x * turn, this._way("KeyQ", "KeyE") * turn, 1).normalize());
    this.dispatchEvent({ type: "change" });
  }
}
/** The same, but the horizon stays level. */
export class FirstPersonControls extends FlyControls {
  constructor(object, domElement) {
    super(object, domElement);
    Object.assign(this, { lookSpeed: 0.005, lookVertical: true, activeLook: true });
  }
  lookAt(...at) {
    this.object.lookAt(...at);
    return this;
  }
  handleResize() {}
  update(delta) {
    if (!this.enabled) return;
    const { object } = this;
    const step = delta * this.movementSpeed;
    object.translateX(this._way("KeyD", "KeyA") * step);
    object.translateY(this._way("KeyR", "KeyF") * step);
    object.translateZ((this._way("KeyS", "KeyW") - (this.autoForward ? 1 : 0)) * step);
    if (!this.activeLook) return;
    const look = new Euler(0, 0, 0, "YXZ").setFromQuaternion(object.quaternion);
    const speed = delta * this.lookSpeed * 5;
    look.set(MathUtils.clamp(look.x - (this.lookVertical ? this._look.y * speed : 0), -1.55, 1.55), look.y - this._look.x * speed, 0, "YXZ");
    object.quaternion.setFromEuler(look);
  }
}

/** Moves objects with the mouse, along a plane that faces the camera. */
export class DragControls extends Controls {
  constructor(objects, camera, domElement) {
    super(camera, null);
    Object.assign(this, { objects, recursive: true, transformGroup: false, raycaster: new Raycaster(), rotateSpeed: 1 });
    if (domElement) this.connect(domElement);
  }
  _listen(element) {
    let [held, over] = [null, null];
    const [plane, offset, point, at] = [new Plane(), new Vector3(), new Vector3(), new Vector2()];
    const aim = (event) => {
      at.set((event.clientX / element.clientWidth) * 2 - 1, 1 - (event.clientY / element.clientHeight) * 2);
      this.raycaster.setFromCamera(at, this.object);
    };
    const find = () => {
      const [hit] = this.raycaster.intersectObjects(this.objects, this.recursive);
      if (!hit) return null;
      let { object } = hit;
      if (this.transformGroup) while (!this.objects.includes(object) && object.parent) object = object.parent;
      return { object, point: hit.point };
    };
    this._on(element, "pointerdown", (event) => {
      if (!this.enabled) return;
      aim(event);
      const found = find();
      if (!found) return;
      held = found.object;
      plane.setFromNormalAndCoplanarPoint(this.object.getWorldDirection(point), held.getWorldPosition(offset));
      if (this.raycaster.ray.intersectPlane(plane, point)) offset.copy(point).sub(held.getWorldPosition(new Vector3()));
      this.dispatchEvent({ type: "dragstart", object: held });
    });
    this._on(document, "pointermove", (event) => {
      if (!this.enabled) return;
      aim(event);
      if (held) {
        if (this.raycaster.ray.intersectPlane(plane, point)) {
          point.sub(offset);
          held.position.copy(held.parent ? held.parent.worldToLocal(point) : point);
        }
        this.dispatchEvent({ type: "drag", object: held });
        return;
      }
      const now = find()?.object ?? null;
      if (now === over) return;
      if (over) this.dispatchEvent({ type: "hoveroff", object: over });
      over = now;
      if (over) this.dispatchEvent({ type: "hoveron", object: over });
    });
    this._on(document, "pointerup", () => {
      if (held) this.dispatchEvent({ type: "dragend", object: held });
      held = null;
    });
  }
  getObjects() { return this.objects; }
  setObjects(objects) { this.objects = objects; }
}

// ---------------------------------------------------------- finished picture

export class Pass {
  constructor() { Object.assign(this, { enabled: true, needsSwap: true, clear: false, renderToScreen: false }); }
  setSize() {}
  render() {}
  dispose() {}
}
export class RenderPass extends Pass {
  constructor(scene, camera, overrideMaterial = null) {
    super();
    Object.assign(this, { scene, camera, overrideMaterial });
  }
}
export class UnrealBloomPass extends Pass {
  constructor(resolution, strength = 1, radius = 0, threshold = 0) {
    super();
    Object.assign(this, { resolution, strength, radius, threshold });
  }
}
/** Ambient occlusion: corners and what stands on something get darker there. The engine works it out for the whole
 * picture, so its samples and how it is smoothed are the engine's own. */
class ShadePass extends Pass {
  constructor(scene, camera, width, height) {
    super();
    Object.assign(this, { scene, camera, width, height });
  }
  setPixelRatio() {}
}
export class GTAOPass extends ShadePass {
  constructor(scene, camera, width = 512, height = 512, parameters, ways) {
    super(scene, camera, width, height);
    Object.assign(this, { output: GTAOPass.OUTPUT.Default, blendIntensity: 1, _ways: { radius: 0.25, scale: 1 } });
    if (ways) this.updateGtaoMaterial(ways);
  }
  updateGtaoMaterial(ways) { Object.assign(this._ways, ways); }
  updatePdMaterial() {}
  setSceneClipBox() {}
  get _shade() { return { strength: this.blendIntensity * this._ways.scale, radius: this._ways.radius }; }
}
GTAOPass.OUTPUT = { Off: -1, Default: 0, Diffuse: 1, Depth: 2, Normal: 3, AO: 4, Denoise: 5 };
export class SSAOPass extends ShadePass {
  constructor(scene, camera, width, height, kernelSize = 32) {
    super(scene, camera, width, height);
    Object.assign(this, { kernelSize, kernelRadius: 8, minDistance: 0.005, maxDistance: 0.1, output: SSAOPass.OUTPUT.Default });
  }
  get _shade() { return { strength: 1, radius: this.kernelRadius }; }
}
SSAOPass.OUTPUT = { Default: 0, SSAO: 1, Blur: 2, Depth: 3, Normal: 4 };
export class OutputPass extends Pass {}
export class ClearPass extends Pass {}
export class CopyPass extends Pass {}

/** Passes that the engine does on its own, or not at all. */
const without = (name) => class extends Pass {
  constructor(...values) {
    super();
    hint(`${name} has no effect here. The engine smooths edges itself`);
    this.values = values;
    this.uniforms = new Proxy({}, { get: (all, key) => (all[key] ??= { value: null }) });
    this.material = { uniforms: this.uniforms };
  }
};
export const ShaderPass = without("a ShaderPass");
export const SMAAPass = without("SMAAPass");
export const FXAAPass = without("FXAAPass");
export const SSAARenderPass = without("SSAARenderPass");
export const TAARenderPass = without("TAARenderPass");
export const SAOPass = without("SAOPass");
export const FilmPass = without("FilmPass");
export const GlitchPass = without("GlitchPass");
export const BokehPass = without("BokehPass");
export const OutlinePass = without("OutlinePass");
export const AfterimagePass = without("AfterimagePass");
const shader = (name) => ({ name, uniforms: {}, vertexShader: "", fragmentShader: "" });
export const FXAAShader = shader("FXAAShader");
export const CopyShader = shader("CopyShader");
export const GammaCorrectionShader = shader("GammaCorrectionShader");
export const VignetteShader = shader("VignetteShader");
export const RGBShiftShader = shader("RGBShiftShader");

export class EffectComposer {
  constructor(renderer) {
    Object.assign(this, { renderer, passes: [], renderToScreen: true });
  }
  addPass(pass) { this.passes.push(pass); }
  insertPass(pass, at) { this.passes.splice(at, 0, pass); }
  removePass(pass) { this.passes = this.passes.filter((one) => one !== pass); }
  render() {
    const { renderer } = this;
    const on = this.passes.filter((pass) => pass.enabled);
    const bloom = on.find((pass) => pass instanceof UnrealBloomPass);
    const shade = on.find((pass) => pass instanceof ShadePass)?._shade;
    renderer._effects = {
      ...(bloom && { bloom: Math.min(2, bloom.strength * 0.5), bloom_from: bloom.threshold }),
      ...(shade && { shade: Math.min(1, Math.max(0, shade.strength)), shade_radius: shade.radius }),
    };
    const { autoClear } = renderer;
    on.filter((pass) => pass instanceof RenderPass).forEach((pass, i) => {
      renderer.autoClear = i === 0 || pass.clear;
      renderer.render(pass.scene, pass.camera);
    });
    renderer.autoClear = autoClear;
  }
  setSize() {}
  setPixelRatio() {}
  reset() {}
  dispose() {}
}

// ---------------------------------------------------------------- the world

// Where each thing of the room is, how it is turned, and its size, as in three.js.
const ROOM_BOXES = [
  [[-10.906, 2.009, 1.846], -0.195, [2.328, 7.905, 4.651]], [[-5.607, -0.754, -0.758], 0.994, [1.97, 1.534, 3.955]],
  [[6.167, 0.857, 7.803], 0.561, [3.927, 6.285, 3.687]], [[-2.017, 0.018, 6.124], 0.333, [2.002, 4.566, 2.064]],
  [[2.291, -0.756, -2.621], -0.286, [1.546, 1.552, 1.496]], [[-2.193, -0.369, -5.547], 0.516, [3.875, 3.487, 2.986]],
];
/** Panels that shine, with their strength. */
const ROOM_PANELS = [
  [[-16.116, 14.37, 8.208], [0.1, 2.428, 2.739], 50], [[-16.109, 18.021, -8.207], [0.1, 2.425, 2.751], 50],
  [[14.904, 12.198, -1.832], [0.15, 4.265, 6.331], 17], [[-0.462, 8.89, 14.52], [4.38, 5.441, 0.088], 43],
  [[3.235, 11.486, -12.541], [2.5, 2, 0.1], 20], [[0, 20, 0], [1, 0.1, 1], 100],
];

/** A bright room with boxes and lamps, for `PMREMGenerator`. */
export class RoomEnvironment extends Scene {
  constructor() {
    super();
    this.name = "RoomEnvironment";
    this.position.y = -3.5;
    const shape = new BoxGeometry();
    const lamp = new PointLight(0xffffff, 900, 28, 2);
    lamp.position.set(0.418, 16.199, 0.3);
    this.add(lamp);
    const put = (material, place, size, turn = 0) => {
      const mesh = new Mesh(shape, material);
      mesh.position.set(...place);
      mesh.scale.set(...size);
      mesh.rotation.y = turn;
      this.add(mesh);
    };
    put(new MeshStandardMaterial({ side: BackSide }), [-0.757, 13.219, 0.717], [31.713, 28.305, 28.591]);
    const plain = new MeshStandardMaterial();
    for (const [place, turn, size] of ROOM_BOXES) put(plain, place, size, turn);
    for (const [place, size, emissiveIntensity] of ROOM_PANELS) {
      put(new MeshStandardMaterial({ color: 0x000000, emissive: 0xffffff, emissiveIntensity }), place, size);
    }
  }
  dispose() {
    this.traverse((object) => {
      object.geometry?.dispose();
      object.material?.dispose();
    });
  }
}

/** A sky, which the engine draws. The height of the sun gives it its colors. */
export class Sky extends Mesh {
  constructor() {
    const values = { turbidity: 2, rayleigh: 1, mieCoefficient: 0.005, mieDirectionalG: 0.8, sunPosition: new Vector3(0, 1, 0), up: new Vector3(0, 1, 0) };
    const uniforms = Object.fromEntries(Object.entries(values).map(([name, value]) => [name, { value }]));
    super(new BufferGeometry(), new ShaderMaterial({ uniforms }));
    this.isSky = true;
  }
}

/** A surface that is smooth as water. */
export class Water extends Mesh {
  constructor(geometry, options = {}) {
    super(geometry, new MeshStandardMaterial({
      color: options.waterColor ?? options.color ?? 0x001e0f, roughness: 0.08, metalness: 0.1, transparent: true, opacity: options.alpha ?? 0.92,
    }));
    // Pages change these with every frame.
    this.material.uniforms = { time: { value: 0 }, sunDirection: { value: new Vector3() }, waterColor: { value: this.material.color }, size: { value: 1 }, distortionScale: { value: 1 } };
    hint("Water has no waves here. The engine has water of its own");
  }
}
export class Reflector extends Mesh {
  constructor(geometry, options = {}) {
    super(geometry, new MeshStandardMaterial({ color: options.color ?? 0x7f7f7f, roughness: 0.02, metalness: 1 }));
  }
  getRenderTarget() { return null; }
  dispose() {}
}

// ---------------------------------------------------------------- collisions

export class Capsule {
  constructor(start = new Vector3(0, 0, 0), end = new Vector3(0, 1, 0), radius = 1) { Object.assign(this, { start, end, radius }); }
  clone() { return new Capsule(this.start.clone(), this.end.clone(), this.radius); }
  set(start, end, radius) {
    this.start.copy(start);
    this.end.copy(end);
    this.radius = radius;
  }
  copy(other) { this.set(other.start, other.end, other.radius); }
  getCenter(to) { return to.copy(this.end).add(this.start).multiplyScalar(0.5); }
  translate(by) {
    this.start.add(by);
    this.end.add(by);
  }
}

/** Finds out where round things touch a level. */
export class Octree {
  constructor(box) {
    this.box = box ?? new Box3();
    this.bounds = new Box3();
    this.triangles = [];
    this.subTrees = [];
  }
  addTriangle(triangle) {
    [triangle.a, triangle.b, triangle.c].forEach((corner) => this.bounds.expandByPoint(corner));
    this.triangles.push(triangle);
    return this;
  }
  build() {
    this.box = this.bounds.clone();
    this._split(0);
    return this;
  }
  /** Halves it until few triangles are left in a part. */
  _split(depth) {
    if (this.triangles.length <= 12 || depth > 20) return;
    const size = this.box.getSize(new Vector3());
    const axis = size.x > size.y && size.x > size.z ? "x" : size.y > size.z ? "y" : "z";
    const middle = (one) => one.a[axis] + one.b[axis] + one.c[axis];
    const sorted = this.triangles.sort((one, other) => middle(one) - middle(other));
    const half = sorted.length >> 1;
    this.subTrees = [sorted.slice(0, half), sorted.slice(half)].map((list) => {
      const part = new Octree();
      list.forEach((one) => part.addTriangle(one));
      part.box = part.bounds;
      part._split(depth + 1);
      return part;
    });
    this.triangles = [];
  }
  fromGraphNode(group) {
    group.updateWorldMatrix(true, true);
    group.traverse((object) => {
      if (!object.isMesh) return;
      const { index, attributes: { position } } = object.geometry;
      const count = index ? index.count : position.count;
      for (let i = 0; i + 2 < count; i += 3) {
        const [a, b, c] = [0, 1, 2].map((k) => new Vector3().fromBufferAttribute(position, index ? index.getX(i + k) : i + k).applyMatrix4(object.matrixWorld));
        this.addTriangle({ a, b, c });
      }
    });
    return this.build();
  }
  clear() {
    Object.assign(this, { box: new Box3(), bounds: new Box3(), triangles: [], subTrees: [] });
    return this;
  }
  _near(box, found = []) {
    if (!this.box.intersectsBox(box)) return found;
    found.push(...this.triangles);
    this.subTrees.forEach((part) => part._near(box, found));
    return found;
  }
  /** Pushes a line with a radius out of every triangle it touches. */
  _push(start, end, radius) {
    const [from, to] = [start.clone(), end.clone()];
    const box = new Box3().expandByPoint(from).expandByPoint(to).expandByScalar(radius);
    const [near, own, away, part] = [new Vector3(), new Vector3(), new Vector3(), new Vector3()];
    const all = new Vector3();
    for (const { a, b, c } of this._near(box)) {
      closest(from, to, a, b, c, own, near);
      away.copy(own).sub(near);
      const normal = part.copy(b).sub(a).cross(own.clone().copy(c).sub(a)).normalize();
      let far = away.length();
      // From behind, it goes back to the front.
      if (away.dot(normal) < 0 && far > radius * 0.5) continue;
      if (far >= radius) continue;
      if (far < 1e-6) away.copy(normal);
      else away.divideScalar(far);
      if (away.dot(normal) < 0) [far] = [-far, away.negate()];
      away.multiplyScalar(radius - far);
      from.add(away);
      to.add(away);
      all.add(away);
    }
    const depth = all.length();
    return depth > 1e-8 ? { normal: all.divideScalar(depth), depth } : false;
  }
  capsuleIntersect(capsule) { return this._push(capsule.start, capsule.end, capsule.radius); }
  sphereIntersect(sphere) { return this._push(sphere.center, sphere.center, sphere.radius); }
  boxIntersect(box) {
    const size = box.getSize(new Vector3());
    return this.sphereIntersect(new Sphere(box.getCenter(new Vector3()), Math.min(size.x, size.y, size.z) / 2));
  }
  rayIntersect(ray) {
    let best = false;
    const point = new Vector3();
    const look = (tree) => {
      if (!ray.intersectBox(tree.box, point)) return;
      for (const triangle of tree.triangles) {
        const { a, b, c } = triangle;
        if (!ray.intersectTriangle(a, b, c, true, point)) continue;
        const distance = point.distanceTo(ray.origin);
        if (!best || distance < best.distance) best = { distance, triangle, position: point.clone() };
      }
      tree.subTrees.forEach(look);
    };
    look(this);
    return best;
  }
}

/** The two closest places of a line and a triangle. */
function closest(from, to, a, b, c, own, near) {
  let best = Infinity;
  const offer = (p, q) => {
    const far = p.distanceToSquared(q);
    if (far >= best) return;
    best = far;
    own.copy(p);
    near.copy(q);
  };
  const normal = b.clone().sub(a).cross(c.clone().sub(a)).normalize();
  const inside = (p) => [[a, b], [b, c], [c, a]].every(([s, e]) => e.clone().sub(s).cross(p.clone().sub(s)).dot(normal) >= 0);
  const [high, low] = [from, to].map((p) => normal.dot(p) - normal.dot(a));
  for (const [p, away] of [[from, high], [to, low]]) {
    const flat = p.clone().addScaledVector(normal, -away);
    if (inside(flat)) offer(p, flat);
  }
  if (high * low < 0) {
    const through = from.clone().lerp(to, high / (high - low));
    if (inside(through)) offer(from.distanceTo(through) > to.distanceTo(through) ? from : to, through);
  }
  for (const [s, e] of [[a, b], [b, c], [c, a]]) {
    const [d1, d2, r] = [to.clone().sub(from), e.clone().sub(s), from.clone().sub(s)];
    const [l1, l2, f] = [d1.lengthSq(), d2.lengthSq(), d2.dot(r)];
    let [t, u] = [0, MathUtils.clamp(f / (l2 || 1), 0, 1)];
    if (l1 > 1e-12) {
      const [k, m] = [d1.dot(r), d1.dot(d2)];
      const under = l1 * l2 - m * m;
      t = under > 1e-12 ? MathUtils.clamp((m * f - k * l2) / under, 0, 1) : 0;
      u = (m * t + f) / (l2 || 1);
      if (u < 0 || u > 1) {
        u = MathUtils.clamp(u, 0, 1);
        t = MathUtils.clamp((m * u - k) / l1, 0, 1);
      }
    }
    offer(from.clone().addScaledVector(d1, t), s.clone().addScaledVector(d2, u));
  }
}

// --------------------------------------------------------------------- noise

/** Smooth random numbers from -1 to 1, the same for the same place. */
export class ImprovedNoise {
  constructor(random = null) {
    const all = [...Array(256).keys()];
    let seed = 1234567;
    const next = random ? () => random.random() : () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    for (let i = 255; i > 0; i--) {
      const k = Math.floor(next() * (i + 1));
      [all[i], all[k]] = [all[k], all[i]];
    }
    Object.defineProperty(this, "_all", { value: [...all, ...all, ...all] });
  }
  noise(x, y = 0, z = 0) {
    const all = this._all;
    const [X, Y, Z] = [x, y, z].map((v) => Math.floor(v) & 255);
    [x, y, z] = [x, y, z].map((v) => v - Math.floor(v));
    const fade = (t) => t * t * t * (t * (t * 6 - 15) + 10);
    const mix = (t, a, b) => a + t * (b - a);
    const slope = (hash, a, b, c) => {
      const h = hash & 15;
      const u = h < 8 ? a : b;
      const v = h < 4 ? b : h === 12 || h === 14 ? a : c;
      return (h & 1 ? -u : u) + (h & 2 ? -v : v);
    };
    const at = (i, j, k) => slope(all[all[all[X + i] + Y + j] + Z + k], x - i, y - j, z - k);
    const [u, v, w] = [fade(x), fade(y), fade(z)];
    return mix(w,
      mix(v, mix(u, at(0, 0, 0), at(1, 0, 0)), mix(u, at(0, 1, 0), at(1, 1, 0))),
      mix(v, mix(u, at(0, 0, 1), at(1, 0, 1)), mix(u, at(0, 1, 1), at(1, 1, 1))));
  }
}
export class SimplexNoise extends ImprovedNoise {
  noise(x, y) { return super.noise(x, y, 0.5); }
  noise3d(x, y, z) { return super.noise(x, y, z); }
}

// --------------------------------------------------------- tools of developers

/** The engine shows its own numbers, so this counts nothing. */
export default class Stats {
  constructor() {
    this.dom = this.domElement = document.createElement("div");
    this.showPanel = this.addPanel = this.begin = this.update = () => {};
    this.end = () => 0;
  }
}

/** Settings of a page. They keep their values, but are not shown. */
export class GUI {
  constructor() {
    this.domElement = document.createElement("div");
    this.children = this.controllers = [];
    hint("GUI is not shown. Its values stay as they are in the script");
  }
  add() {
    const row = {};
    for (const name of ["name", "min", "max", "step", "onChange", "onFinishChange", "listen", "options", "show", "hide", "enable", "disable", "decimals", "updateDisplay", "setValue"]) row[name] = () => row;
    return row;
  }
  addColor() { return this.add(); }
  addFolder() { return this; }
  open() { return this; }
  close() { return this; }
  title() { return this; }
  onChange() { return this; }
  show() { return this; }
  hide() { return this; }
  destroy() {}
}
