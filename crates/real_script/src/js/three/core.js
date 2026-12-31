// The scene: objects, shapes, materials, lights and cameras, with the names
// that three.js has.
import {
  Box3, Color, Euler, MathUtils, Matrix3, Matrix4, NoColorSpace, Quaternion, Ray, Sphere, Triangle, Vector2, Vector3,
  Vector4,
} from "./math.js";

export const REVISION = "185";

// Numbers as in three.js, because pages also write them down.
export const [FrontSide, BackSide, DoubleSide] = [0, 1, 2];
export const [NoBlending, NormalBlending, AdditiveBlending, SubtractiveBlending, MultiplyBlending, CustomBlending] =
  [0, 1, 2, 3, 4, 5];
export const [AddEquation, SubtractEquation, ReverseSubtractEquation, MinEquation, MaxEquation] = [100, 101, 102, 103, 104];
export const [ZeroFactor, OneFactor, SrcColorFactor, OneMinusSrcColorFactor, SrcAlphaFactor, OneMinusSrcAlphaFactor] =
  [200, 201, 202, 203, 204, 205];
export const [DstAlphaFactor, OneMinusDstAlphaFactor, DstColorFactor, OneMinusDstColorFactor] = [206, 207, 208, 209];
export const [NeverDepth, AlwaysDepth, LessDepth, LessEqualDepth, EqualDepth, GreaterEqualDepth, GreaterDepth, NotEqualDepth] =
  [0, 1, 2, 3, 4, 5, 6, 7];
export const [MultiplyOperation, MixOperation, AddOperation] = [0, 1, 2];
export const [RepeatWrapping, ClampToEdgeWrapping, MirroredRepeatWrapping] = [1000, 1001, 1002];
export const [WebGLCoordinateSystem, WebGPUCoordinateSystem] = [2000, 2001];
export const [BasicDepthPacking, RGBADepthPacking] = [3200, 3201];
export const [NearestFilter, NearestMipmapNearestFilter, NearestMipmapLinearFilter] = [1003, 1004, 1005];
export const [LinearFilter, LinearMipmapNearestFilter, LinearMipmapLinearFilter] = [1006, 1007, 1008];
export const [UnsignedByteType, UnsignedShortType, UnsignedIntType, FloatType, HalfFloatType] = [1009, 1012, 1014, 1015, 1016];
export const [RedFormat, RGBFormat, RGBAFormat] = [1028, 1022, 1023];
export const [StaticDrawUsage, DynamicDrawUsage, StreamDrawUsage] = [35044, 35048, 35040];
export const [NoToneMapping, LinearToneMapping, ReinhardToneMapping, CineonToneMapping, ACESFilmicToneMapping] =
  [0, 1, 2, 3, 4];
export const [AgXToneMapping, NeutralToneMapping] = [6, 7];
export const [BasicShadowMap, PCFShadowMap, PCFSoftShadowMap, VSMShadowMap] = [0, 1, 2, 3];
export const [UVMapping, EquirectangularReflectionMapping, EquirectangularRefractionMapping] = [300, 303, 304];
export const [ZeroStencilOp, KeepStencilOp, ReplaceStencilOp, IncrementStencilOp, DecrementStencilOp] = [0, 7680, 7681, 7682, 7683];
export const [IncrementWrapStencilOp, DecrementWrapStencilOp, InvertStencilOp] = [34055, 34056, 5386];
export const [NeverStencilFunc, LessStencilFunc, EqualStencilFunc, LessEqualStencilFunc] = [512, 513, 514, 515];
export const [GreaterStencilFunc, NotEqualStencilFunc, GreaterEqualStencilFunc, AlwaysStencilFunc] = [516, 517, 518, 519];
export const [LoopOnce, LoopRepeat, LoopPingPong] = [2200, 2201, 2202];
export const [InterpolateDiscrete, InterpolateLinear, InterpolateSmooth] = [2300, 2301, 2302];

const warned = new Set();
/** Some pages make hundreds of materials that all have the same in them. */
function warnOnce(text) {
  if (warned.has(text)) return;
  warned.add(text);
  console.warn(text);
}

export class EventDispatcher {
  addEventListener(type, listener) {
    const all = (this._listeners ??= {});
    if (!(all[type] ??= []).includes(listener)) all[type].push(listener);
  }
  hasEventListener(type, listener) { return this._listeners?.[type]?.includes(listener) ?? false; }
  removeEventListener(type, listener) {
    const list = this._listeners?.[type];
    if (list) this._listeners[type] = list.filter((one) => one !== listener);
  }
  dispatchEvent(event) {
    const list = this._listeners?.[event.type];
    if (!list?.length) return;
    event.target = this;
    for (const listener of [...list]) listener.call(this, event);
    event.target = null;
  }
}

export class Layers {
  constructor() {
    this.mask = 1;
  }
  set(channel) { this.mask = (1 << channel) >>> 0; }
  enable(channel) { this.mask |= 1 << channel; }
  enableAll() { this.mask = -1; }
  toggle(channel) { this.mask ^= 1 << channel; }
  disable(channel) { this.mask &= ~(1 << channel); }
  disableAll() { this.mask = 0; }
  test(layers) { return (this.mask & layers.mask) !== 0; }
  isEnabled(channel) { return (this.mask & (1 << channel)) !== 0; }
}

// -------------------------------------------------------------------- objects

let objects = 0;
const follow = $engine.maths?.follow;
const place = new Vector3();
const turn = new Quaternion();
const size = new Vector3();
const about = new Matrix4();
const axes = { x: new Vector3(1, 0, 0), y: new Vector3(0, 1, 0), z: new Vector3(0, 0, 1) };

export class Object3D extends EventDispatcher {
  constructor() {
    super();
    const position = new Vector3();
    const rotation = new Euler();
    const quaternion = new Quaternion();
    const scale = new Vector3(1, 1, 1);
    rotation._onChange(() => void quaternion.setFromEuler(rotation, false));
    quaternion._onChange(() => void rotation.setFromQuaternion(quaternion, undefined, false));
    const fixed = { position, rotation, quaternion, scale, id: objects++ };
    for (const [name, value] of Object.entries(fixed)) {
      Object.defineProperty(this, name, { value, enumerable: true, configurable: true });
    }
    this.uuid = MathUtils.generateUUID();
    this.name = "";
    this.type = "Object3D";
    this.parent = null;
    this.children = [];
    this.up = Object3D.DEFAULT_UP.clone();
    this.matrix = new Matrix4();
    this.matrixWorld = new Matrix4();
    this.matrixAutoUpdate = true;
    this.matrixWorldAutoUpdate = true;
    this.matrixWorldNeedsUpdate = true;
    this.layers = new Layers();
    this.visible = true;
    this.castShadow = false;
    this.receiveShadow = false;
    this.frustumCulled = true;
    this.renderOrder = 0;
    this.animations = [];
    this.userData = {};
    /** What the matrix was made from, to see whether it changed. */
    this._made = [NaN, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    /** Counts how often its place in the world was made anew. */
    this._moves = 0;
    // How it is shown, as long as it stays the same, see `three/render.js`.
    this._quick = null;
  }
  onBeforeRender() {}
  onAfterRender() {}

  applyMatrix4(matrix) {
    if (this.matrixAutoUpdate) this.updateMatrix();
    this.matrix.premultiply(matrix);
    this.matrix.decompose(this.position, this.quaternion, this.scale);
  }
  applyQuaternion(q) {
    this.quaternion.premultiply(q);
    return this;
  }
  setRotationFromAxisAngle(axis, angle) { this.quaternion.setFromAxisAngle(axis, angle); }
  setRotationFromEuler(euler) { this.quaternion.setFromEuler(euler); }
  setRotationFromMatrix(m) { this.quaternion.setFromRotationMatrix(m); }
  setRotationFromQuaternion(q) { this.quaternion.copy(q); }
  rotateOnAxis(axis, angle) {
    this.quaternion.multiply(turn.setFromAxisAngle(axis, angle));
    return this;
  }
  rotateOnWorldAxis(axis, angle) {
    this.quaternion.premultiply(turn.setFromAxisAngle(axis, angle));
    return this;
  }
  rotateX(angle) { return this.rotateOnAxis(axes.x, angle); }
  rotateY(angle) { return this.rotateOnAxis(axes.y, angle); }
  rotateZ(angle) { return this.rotateOnAxis(axes.z, angle); }
  translateOnAxis(axis, distance) {
    this.position.addScaledVector(place.copy(axis).applyQuaternion(this.quaternion), distance);
    return this;
  }
  translateX(distance) { return this.translateOnAxis(axes.x, distance); }
  translateY(distance) { return this.translateOnAxis(axes.y, distance); }
  translateZ(distance) { return this.translateOnAxis(axes.z, distance); }
  localToWorld(vector) {
    this.updateWorldMatrix(true, false);
    return vector.applyMatrix4(this.matrixWorld);
  }
  worldToLocal(vector) {
    this.updateWorldMatrix(true, false);
    return vector.applyMatrix4(about.copy(this.matrixWorld).invert());
  }
  lookAt(x, y, z) {
    const target = x.isVector3 ? x.clone() : new Vector3(x, y, z);
    this.updateWorldMatrix(true, false);
    const own = new Vector3().setFromMatrixPosition(this.matrixWorld);
    // Cameras and lights look along -Z, everything else along +Z.
    if (this.isCamera || this.isLight) about.identity().lookAt(own, target, this.up);
    else about.identity().lookAt(target, own, this.up);
    this.quaternion.setFromRotationMatrix(about);
    if (this.parent) {
      about.extractRotation(this.parent.matrixWorld);
      this.quaternion.premultiply(turn.setFromRotationMatrix(about).invert());
    }
  }

  add(...all) {
    for (const object of all) {
      if (object === this) {
        console.error("an object cannot be added to itself");
      } else if (object?.isObject3D) {
        object.removeFromParent();
        object.parent = this;
        this.children.push(object);
        object.matrixWorldNeedsUpdate = true;
        object.dispatchEvent({ type: "added" });
        this.dispatchEvent({ type: "childadded", child: object });
      } else {
        console.error("only objects such as meshes and groups can be added");
      }
    }
    return this;
  }
  remove(...all) {
    for (const object of all) {
      const index = this.children.indexOf(object);
      if (index === -1) continue;
      object.parent = null;
      this.children.splice(index, 1);
      object.dispatchEvent({ type: "removed" });
      this.dispatchEvent({ type: "childremoved", child: object });
    }
    return this;
  }
  removeFromParent() {
    this.parent?.remove(this);
    return this;
  }
  clear() { return this.remove(...[...this.children]); }
  attach(object) {
    this.updateWorldMatrix(true, false);
    about.copy(this.matrixWorld).invert();
    if (object.parent) {
      object.parent.updateWorldMatrix(true, false);
      about.multiply(object.parent.matrixWorld);
    }
    object.applyMatrix4(about);
    this.add(object);
    object.updateWorldMatrix(false, true);
    return this;
  }
  getObjectById(id) { return this.getObjectByProperty("id", id); }
  getObjectByName(name) { return this.getObjectByProperty("name", name); }
  getObjectByProperty(name, value) {
    if (this[name] === value) return this;
    for (const child of this.children) {
      const found = child.getObjectByProperty(name, value);
      if (found) return found;
    }
    return undefined;
  }
  getObjectsByProperty(name, value, found = []) {
    this.traverse((object) => void (object[name] === value && found.push(object)));
    return found;
  }
  getWorldPosition(to) {
    this.updateWorldMatrix(true, false);
    return to.setFromMatrixPosition(this.matrixWorld);
  }
  getWorldQuaternion(to) {
    this.updateWorldMatrix(true, false);
    this.matrixWorld.decompose(place, to, size);
    return to;
  }
  getWorldScale(to) {
    this.updateWorldMatrix(true, false);
    this.matrixWorld.decompose(place, turn, to);
    return to;
  }
  getWorldDirection(to) {
    this.updateWorldMatrix(true, false);
    const e = this.matrixWorld.elements;
    return to.set(e[8], e[9], e[10]).normalize();
  }
  traverse(run) {
    run(this);
    for (const child of [...this.children]) child.traverse(run);
  }
  traverseVisible(run) {
    if (!this.visible) return;
    run(this);
    for (const child of [...this.children]) child.traverseVisible(run);
  }
  traverseAncestors(run) {
    if (!this.parent) return;
    run(this.parent);
    this.parent.traverseAncestors(run);
  }
  updateMatrix() {
    const { position: p, quaternion: q, scale: s, _made: m } = this;
    if (
      m[0] === p.x && m[1] === p.y && m[2] === p.z && m[3] === q._x && m[4] === q._y && m[5] === q._z &&
      m[6] === q._w && m[7] === s.x && m[8] === s.y && m[9] === s.z && !this._foreign()
    ) return;
    m[0] = p.x; m[1] = p.y; m[2] = p.z; m[3] = q._x; m[4] = q._y; m[5] = q._z;
    m[6] = q._w; m[7] = s.x; m[8] = s.y; m[9] = s.z;
    this.matrix.compose(p, q, s);
    this._own = this.matrix.elements[0] + this.matrix.elements[5] + this.matrix.elements[12];
    this.matrixWorldNeedsUpdate = true;
  }
  /** Whether somebody else wrote into the matrix since it was made. */
  _foreign() {
    const e = this.matrix.elements;
    return this._own !== e[0] + e[5] + e[12];
  }
  updateMatrixWorld(force) {
    if (follow !== undefined) {
      follow(this, Boolean(force), usualFollow, usualUpdate);
      return;
    }
    if (this.matrixAutoUpdate) this.updateMatrix();
    if (this.matrixWorldNeedsUpdate || force) {
      if (this.matrixWorldAutoUpdate) {
        if (this.parent) this.matrixWorld.multiplyMatrices(this.parent.matrixWorld, this.matrix);
        else this.matrixWorld.copy(this.matrix);
        this._moves++;
      }
      this.matrixWorldNeedsUpdate = false;
      force = true;
    }
    const { children } = this;
    if (children.length === 0) return;
    for (let i = 0; i < children.length; i++) children[i].updateMatrixWorld(force);
  }
  updateWorldMatrix(parents, children) {
    if (parents && this.parent) this.parent.updateWorldMatrix(true, false);
    if (this.matrixAutoUpdate) this.updateMatrix();
    if (this.matrixWorldAutoUpdate) {
      if (this.parent) this.matrixWorld.multiplyMatrices(this.parent.matrixWorld, this.matrix);
      else this.matrixWorld.copy(this.matrix);
    }
    // Others below have to follow when the picture is drawn.
    this.matrixWorldNeedsUpdate = true;
    if (children) this.children.forEach((child) => child.updateWorldMatrix(false, true));
  }
  raycast() {}
  clone(deep = true) { return new this.constructor().copy(this, deep); }
  copy(source, deep = true) {
    this.name = source.name;
    this.up.copy(source.up);
    this.position.copy(source.position);
    this.rotation.order = source.rotation.order;
    this.quaternion.copy(source.quaternion);
    this.scale.copy(source.scale);
    this.matrix.copy(source.matrix);
    this.matrixWorld.copy(source.matrixWorld);
    this.matrixAutoUpdate = source.matrixAutoUpdate;
    this.matrixWorldAutoUpdate = source.matrixWorldAutoUpdate;
    this.matrixWorldNeedsUpdate = true;
    this.layers.mask = source.layers.mask;
    this.visible = source.visible;
    this.castShadow = source.castShadow;
    this.receiveShadow = source.receiveShadow;
    this.frustumCulled = source.frustumCulled;
    this.renderOrder = source.renderOrder;
    this.animations = [...source.animations];
    this.userData = JSON.parse(JSON.stringify(source.userData));
    if (deep) source.children.forEach((child) => this.add(child.clone()));
    return this;
  }
}
Object3D.prototype.isObject3D = true;
/** What all objects do unless a page or a kind of object has its own way. On computers the engine does it. */
const { updateMatrixWorld: usualFollow, updateMatrix: usualUpdate } = Object3D.prototype;
Object3D.DEFAULT_UP = new Vector3(0, 1, 0);

export class Group extends Object3D {
  constructor() {
    super();
    this.type = "Group";
  }
}
Group.prototype.isGroup = true;

export class Scene extends Object3D {
  constructor() {
    super();
    this.type = "Scene";
    this.background = null;
    this.environment = null;
    this.fog = null;
    this.backgroundIntensity = 1;
    this.backgroundBlurriness = 0;
    this.backgroundRotation = new Euler();
    this.environmentIntensity = 1;
    this.environmentRotation = new Euler();
    this.overrideMaterial = null;
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.background = source.background?.clone?.() ?? source.background;
    this.environment = source.environment;
    this.fog = source.fog?.clone() ?? null;
    this.environmentIntensity = source.environmentIntensity;
    return this;
  }
}
Scene.prototype.isScene = true;

export class Fog {
  constructor(color, near = 1, far = 1000) {
    this.name = "";
    this.color = new Color(color);
    this.near = near;
    this.far = far;
  }
  clone() { return new Fog(this.color, this.near, this.far); }
}
Fog.prototype.isFog = true;

export class FogExp2 {
  constructor(color, density = 0.00025) {
    this.name = "";
    this.color = new Color(color);
    this.density = density;
  }
  clone() { return new FogExp2(this.color, this.density); }
}
FogExp2.prototype.isFogExp2 = true;

// --------------------------------------------------------------------- shapes

export class BufferAttribute {
  constructor(array, itemSize, normalized = false) {
    if (Array.isArray(array)) throw new TypeError("a BufferAttribute needs a typed array, such as new Float32Array([…])");
    this.name = "";
    this.array = array;
    this.itemSize = itemSize;
    this.count = array === undefined ? 0 : array.length / itemSize;
    this.normalized = normalized;
    this.usage = StaticDrawUsage;
    this.updateRanges = [];
    this.version = 0;
  }
  set needsUpdate(value) { if (value) this.version++; }
  onUploadCallback() {}
  onUpload(run) {
    this.onUploadCallback = run;
    return this;
  }
  setUsage(value) {
    this.usage = value;
    return this;
  }
  addUpdateRange(start, count) { this.updateRanges.push({ start, count }); }
  clearUpdateRanges() { this.updateRanges.length = 0; }
  copy(source) {
    this.name = source.name;
    this.array = new source.array.constructor(source.array);
    this.itemSize = source.itemSize;
    this.count = source.count;
    this.normalized = source.normalized;
    this.usage = source.usage;
    return this;
  }
  clone() { return new this.constructor(this.array, this.itemSize).copy(this); }
  copyArray(array) {
    this.array.set(array);
    return this;
  }
  copyAt(index, attribute, from) {
    for (let i = 0; i < this.itemSize; i++) this.setComponent(index, i, attribute.getComponent(from, i));
    return this;
  }
  set(values, offset = 0) {
    this.array.set(values, offset);
    return this;
  }
  /** How much one step of a whole number is worth. */
  get _unit() {
    if (!this.normalized) return 1;
    const all = { Uint8Array: 255, Uint8ClampedArray: 255, Int8Array: 127, Uint16Array: 65535, Int16Array: 32767, Uint32Array: 4294967295 };
    return 1 / (all[this.array.constructor.name] ?? 1);
  }
  getComponent(i, part) { return this.array[i * this.itemSize + part] * (this.normalized ? this._unit : 1); }
  setComponent(i, part, value) {
    this.array[i * this.itemSize + part] = this.normalized ? Math.round(value / this._unit) : value;
    return this;
  }
  // Pages read whole shapes with these, so they do it themselves.
  getX(i) { return this.normalized ? this.getComponent(i, 0) : this.array[i * this.itemSize]; }
  getY(i) { return this.normalized ? this.getComponent(i, 1) : this.array[i * this.itemSize + 1]; }
  getZ(i) { return this.normalized ? this.getComponent(i, 2) : this.array[i * this.itemSize + 2]; }
  getW(i) { return this.getComponent(i, 3); }
  setX(i, x) { return this.setComponent(i, 0, x); }
  setY(i, y) { return this.setComponent(i, 1, y); }
  setZ(i, z) { return this.setComponent(i, 2, z); }
  setW(i, w) { return this.setComponent(i, 3, w); }
  setXY(i, x, y) { return this.setX(i, x).setY(i, y); }
  setXYZ(i, x, y, z) { return this.setX(i, x).setY(i, y).setZ(i, z); }
  setXYZW(i, x, y, z, w) { return this.setXYZ(i, x, y, z).setW(i, w); }
  _each(change) {
    for (let i = 0; i < this.count; i++) {
      const v = change(new Vector3().fromBufferAttribute(this, i));
      this.setXYZ(i, v.x, v.y, v.z);
    }
    return this;
  }
  applyMatrix3(m) {
    if (this.itemSize !== 2) return this._each((v) => v.applyMatrix3(m));
    for (let i = 0; i < this.count; i++) {
      const v = new Vector2(this.getX(i), this.getY(i)).applyMatrix3(m);
      this.setXY(i, v.x, v.y);
    }
    return this;
  }
  /** Its numbers, if they are simply three for each point. Large shapes are
   * then changed without a vector for every point, which takes much longer. */
  get _points() { return this.itemSize === 3 && !this.normalized && this.isBufferAttribute ? this.array : null; }
  applyMatrix4(m) {
    const all = this._points;
    const [a, b, c, p, d, e, f, q, g, h, i, r, x, y, z, w] = m.elements;
    if (!all || p !== 0 || q !== 0 || r !== 0 || w !== 1) return this._each((v) => v.applyMatrix4(m));
    if ($engine.shapes("move", [all], [this.count, a, b, c, d, e, f, g, h, i, x, y, z])) return this;
    for (let at = 0, end = this.count * 3; at < end; at += 3) {
      const u = all[at], v = all[at + 1], o = all[at + 2];
      all[at] = a * u + d * v + g * o + x;
      all[at + 1] = b * u + e * v + h * o + y;
      all[at + 2] = c * u + f * v + i * o + z;
    }
    return this;
  }
  applyNormalMatrix(m) {
    const all = this._points;
    if (!all) return this._each((v) => v.applyNormalMatrix(m));
    const [a, b, c, d, e, f, g, h, i] = m.elements;
    if ($engine.shapes("turn", [all], [this.count, a, b, c, d, e, f, g, h, i])) return this;
    for (let at = 0, end = this.count * 3; at < end; at += 3) {
      const u = all[at], v = all[at + 1], o = all[at + 2];
      const x = a * u + d * v + g * o, y = b * u + e * v + h * o, z = c * u + f * v + i * o;
      const length = Math.sqrt(x * x + y * y + z * z) || 1;
      all[at] = x / length;
      all[at + 1] = y / length;
      all[at + 2] = z / length;
    }
    return this;
  }
  transformDirection(m) { return this._each((v) => v.transformDirection(m)); }
}
BufferAttribute.prototype.isBufferAttribute = true;

const typed = (Kind) => class extends BufferAttribute {
  constructor(array, itemSize, normalized) {
    super(array instanceof Kind ? array : new Kind(array), itemSize, normalized);
  }
};
export const Float32BufferAttribute = typed(Float32Array);
export const Uint32BufferAttribute = typed(Uint32Array);
export const Uint16BufferAttribute = typed(Uint16Array);
export const Uint8BufferAttribute = typed(Uint8Array);
export const Uint8ClampedBufferAttribute = typed(Uint8ClampedArray);
export const Int32BufferAttribute = typed(Int32Array);
export const Int16BufferAttribute = typed(Int16Array);
export const Int8BufferAttribute = typed(Int8Array);

export class InstancedBufferAttribute extends BufferAttribute {
  constructor(array, itemSize, normalized, meshPerAttribute = 1) {
    super(array, itemSize, normalized);
    this.meshPerAttribute = meshPerAttribute;
  }
}
InstancedBufferAttribute.prototype.isInstancedBufferAttribute = true;

export class InterleavedBuffer {
  constructor(array, stride) {
    this.array = array;
    this.stride = stride;
    this.count = array.length / stride;
    this.version = 0;
  }
  set needsUpdate(value) { if (value) this.version++; }
}
InterleavedBuffer.prototype.isInterleavedBuffer = true;

export class InterleavedBufferAttribute {
  constructor(data, itemSize, offset, normalized = false) {
    this.data = data;
    this.itemSize = itemSize;
    this.offset = offset;
    this.normalized = normalized;
  }
  get count() { return this.data.count; }
  get version() { return this.data.version; }
  /** Every value after the other, which is what the engine reads. */
  get array() {
    const all = new Float32Array(this.count * this.itemSize);
    for (let i = 0; i < all.length; i++) {
      all[i] = this.data.array[Math.floor(i / this.itemSize) * this.data.stride + this.offset + (i % this.itemSize)];
    }
    return all;
  }
  set needsUpdate(value) { this.data.needsUpdate = value; }
  getComponent(i, part) { return this.data.array[i * this.data.stride + this.offset + part]; }
  setComponent(i, part, value) {
    this.data.array[i * this.data.stride + this.offset + part] = value;
    return this;
  }
  clone() { return new BufferAttribute(this.array, this.itemSize, this.normalized); }
}
InterleavedBufferAttribute.prototype.isInterleavedBufferAttribute = true;
["getX", "getY", "getZ"].forEach((name, part) => {
  InterleavedBufferAttribute.prototype[name] = function (i) { return this.getComponent(i, part); };
});
for (const name of ["getW", "setX", "setY", "setZ", "setW", "setXY", "setXYZ", "setXYZW", "_each", "applyMatrix4", "applyNormalMatrix"]) {
  InterleavedBufferAttribute.prototype[name] = BufferAttribute.prototype[name];
}

let geometries = 0;
export class BufferGeometry extends EventDispatcher {
  constructor() {
    super();
    this.id = geometries++;
    this.uuid = MathUtils.generateUUID();
    this.name = "";
    this.type = "BufferGeometry";
    this.index = null;
    this.attributes = {};
    this.morphAttributes = {};
    this.groups = [];
    this.boundingBox = null;
    this.boundingSphere = null;
    this.drawRange = { start: 0, count: Infinity };
    this.userData = {};
  }
  getIndex() { return this.index; }
  setIndex(index) {
    if (Array.isArray(index)) index = new Uint32BufferAttribute(index, 1);
    this.index = index;
    return this;
  }
  getAttribute(name) { return this.attributes[name]; }
  setAttribute(name, attribute) {
    this.attributes[name] = attribute;
    return this;
  }
  deleteAttribute(name) {
    delete this.attributes[name];
    return this;
  }
  hasAttribute(name) { return this.attributes[name] !== undefined; }
  addGroup(start, count, materialIndex = 0) { this.groups.push({ start, count, materialIndex }); }
  clearGroups() { this.groups = []; }
  setDrawRange(start, count) {
    this.drawRange.start = start;
    this.drawRange.count = count;
  }
  setFromPoints(points) {
    const all = points.flatMap((p) => [p.x, p.y, p.z ?? 0]);
    const old = this.attributes.position;
    if (old && old.array.length >= all.length) {
      old.array.set(all);
      old.needsUpdate = true;
      this.setDrawRange(0, points.length);
    } else {
      this.setAttribute("position", new Float32BufferAttribute(all, 3));
    }
    return this;
  }
  applyMatrix4(m) {
    const { position, normal, tangent } = this.attributes;
    if (position) {
      position.applyMatrix4(m);
      position.needsUpdate = true;
    }
    if (normal) {
      normal.applyNormalMatrix(new Matrix3().getNormalMatrix(m));
      normal.needsUpdate = true;
    }
    if (tangent) {
      tangent.transformDirection(m);
      tangent.needsUpdate = true;
    }
    if (this.boundingBox) this.computeBoundingBox();
    if (this.boundingSphere) this.computeBoundingSphere();
    return this;
  }
  applyQuaternion(q) { return this.applyMatrix4(new Matrix4().makeRotationFromQuaternion(q)); }
  rotateX(angle) { return this.applyMatrix4(new Matrix4().makeRotationX(angle)); }
  rotateY(angle) { return this.applyMatrix4(new Matrix4().makeRotationY(angle)); }
  rotateZ(angle) { return this.applyMatrix4(new Matrix4().makeRotationZ(angle)); }
  translate(x, y, z) { return this.applyMatrix4(new Matrix4().makeTranslation(x, y, z)); }
  scale(x, y, z) { return this.applyMatrix4(new Matrix4().makeScale(x, y, z)); }
  lookAt(vector) {
    const object = new Object3D();
    object.lookAt(vector);
    object.updateMatrix();
    return this.applyMatrix4(object.matrix);
  }
  center() {
    this.computeBoundingBox();
    const middle = this.boundingBox.getCenter(new Vector3()).negate();
    return this.translate(middle.x, middle.y, middle.z);
  }
  computeBoundingBox() {
    this.boundingBox ??= new Box3();
    const { position } = this.attributes;
    if (position) this.boundingBox.setFromBufferAttribute(position);
    else this.boundingBox.makeEmpty();
  }
  computeBoundingSphere() {
    this.boundingSphere ??= new Sphere();
    const { position } = this.attributes;
    if (!position) return;
    const { center } = this.boundingSphere;
    new Box3().setFromBufferAttribute(position).getCenter(center);
    let far = 0;
    const all = position._points;
    if (all) {
      const { x, y, z } = center;
      const found = $engine.shapes("far", [all], [position.count, x, y, z]);
      if (found) far = found[0];
      else for (let i = 0, end = position.count * 3; i < end; i += 3) {
        const a = all[i] - x, b = all[i + 1] - y, c = all[i + 2] - z, away = a * a + b * b + c * c;
        if (away > far) far = away;
      }
    } else for (let i = 0; i < position.count; i++) far = Math.max(far, center.distanceToSquared(place.fromBufferAttribute(position, i)));
    this.boundingSphere.radius = Math.sqrt(far);
  }
  computeVertexNormals() {
    const { index, attributes: { position } } = this;
    if (!position) return;
    const all = new Float32Array(position.count * 3);
    const points = position._points, order = index?.isBufferAttribute ? index.array : null;
    if (points && (order || !index) && $engine.shapes("normals", [points, all, order], [position.count, (index ?? position).count])) {
      return this._setNormals(all);
    }
    if (points && (order || !index)) {
      for (let i = 0, end = index ? index.count : position.count; i + 2 < end; i += 3) {
        const p = (order ? order[i] : i) * 3, q = (order ? order[i + 1] : i + 1) * 3, r = (order ? order[i + 2] : i + 2) * 3;
        const x = points[q], y = points[q + 1], z = points[q + 2];
        const ax = points[r] - x, ay = points[r + 1] - y, az = points[r + 2] - z;
        const bx = points[p] - x, by = points[p + 1] - y, bz = points[p + 2] - z;
        const nx = ay * bz - az * by, ny = az * bx - ax * bz, nz = ax * by - ay * bx;
        all[p] += nx; all[p + 1] += ny; all[p + 2] += nz;
        all[q] += nx; all[q + 1] += ny; all[q + 2] += nz;
        all[r] += nx; all[r + 1] += ny; all[r + 2] += nz;
      }
      this._setNormals(all);
      return;
    }
    const [a, b, c] = [new Vector3(), new Vector3(), new Vector3()];
    const corners = index ? index.count : position.count;
    for (let i = 0; i + 2 < corners; i += 3) {
      const at = [0, 1, 2].map((k) => (index ? index.getX(i + k) : i + k));
      a.fromBufferAttribute(position, at[0]);
      b.fromBufferAttribute(position, at[1]);
      c.fromBufferAttribute(position, at[2]);
      c.sub(b).cross(a.sub(b));
      for (const k of at) {
        all[k * 3] += c.x;
        all[k * 3 + 1] += c.y;
        all[k * 3 + 2] += c.z;
      }
    }
    this._setNormals(all);
  }
  _setNormals(all) {
    const normal = new BufferAttribute(all, 3);
    normal.version = (this.attributes.normal?.version ?? -1) + 1;
    this.setAttribute("normal", normal);
    this.normalizeNormals();
  }
  normalizeNormals() {
    const { normal } = this.attributes;
    const all = normal._points;
    if (!all) return void normal._each((v) => v.normalize());
    if ($engine.shapes("normalize", [all], [normal.count])) return;
    for (let i = 0, end = normal.count * 3; i < end; i += 3) {
      const x = all[i], y = all[i + 1], z = all[i + 2], length = Math.sqrt(x * x + y * y + z * z) || 1;
      all[i] = x / length;
      all[i + 1] = y / length;
      all[i + 2] = z / length;
    }
  }
  computeTangents() {}
  toNonIndexed() {
    if (!this.index) return this;
    const flat = new BufferGeometry();
    const { count } = this.index;
    const order = this.index.isBufferAttribute ? this.index.array : Uint32Array.from({ length: count }, (_, i) => this.index.getX(i));
    for (const [name, attribute] of Object.entries(this.attributes)) {
      const { itemSize, array } = attribute;
      const to = new array.constructor(count * itemSize);
      const isDone = $engine.shapes("pick", [to, array, order], [count, itemSize, array.BYTES_PER_ELEMENT]);
      for (let i = 0, at = 0; i < count && !isDone; i++) {
        for (let from = order[i] * itemSize, end = from + itemSize; from < end; from++) to[at++] = array[from];
      }
      flat.setAttribute(name, new BufferAttribute(to, itemSize, attribute.normalized));
    }
    this.groups.forEach((group) => flat.addGroup(group.start, group.count, group.materialIndex));
    return flat;
  }
  clone() { return new BufferGeometry().copy(this); }
  copy(source) {
    this.name = source.name;
    this.index = source.index?.clone() ?? null;
    this.attributes = {};
    for (const [name, attribute] of Object.entries(source.attributes)) this.setAttribute(name, attribute.clone());
    this.groups = source.groups.map((group) => ({ ...group }));
    this.boundingBox = source.boundingBox?.clone() ?? null;
    this.boundingSphere = source.boundingSphere?.clone() ?? null;
    this.drawRange = { ...source.drawRange };
    this.userData = source.userData;
    return this;
  }
  dispose() { this.dispatchEvent({ type: "dispose" }); }
}
BufferGeometry.prototype.isBufferGeometry = true;

/** One shape drawn many times. Attributes that are an `InstancedBufferAttribute`
 * have one value for each copy, and a shader puts them where they belong. */
export class InstancedBufferGeometry extends BufferGeometry {
  constructor() {
    super();
    this.type = "InstancedBufferGeometry";
    this.instanceCount = Infinity;
  }
  copy(source) {
    super.copy(source);
    this.instanceCount = source.instanceCount;
    return this;
  }
  /** How many can be drawn. */
  get _copies() {
    const own = Object.values(this.attributes).filter((one) => one.isInstancedBufferAttribute);
    const most = Math.min(this.instanceCount, ...own.map((one) => one.count * (one.meshPerAttribute ?? 1)));
    return Number.isFinite(most) ? Math.max(0, Math.floor(most)) : 1;
  }
}
InstancedBufferGeometry.prototype.isInstancedBufferGeometry = true;

// ------------------------------------------------------- textures, materials

let textures = 0;
export class Texture extends EventDispatcher {
  constructor(image = null, mapping = UVMapping, wrapS = ClampToEdgeWrapping, wrapT = ClampToEdgeWrapping,
    magFilter = LinearFilter, minFilter = LinearMipmapLinearFilter, format = RGBAFormat, type = UnsignedByteType,
    anisotropy = 1, colorSpace = NoColorSpace) {
    super();
    Object.assign(this, { mapping, wrapS, wrapT, magFilter, minFilter, format, type, anisotropy, colorSpace });
    this.id = textures++;
    this.uuid = MathUtils.generateUUID();
    this.name = "";
    this.image = image;
    this.channel = 0;
    this.offset = new Vector2(0, 0);
    this.repeat = new Vector2(1, 1);
    this.center = new Vector2(0, 0);
    this.rotation = 0;
    this.matrixAutoUpdate = true;
    this.matrix = new Matrix3();
    this.generateMipmaps = true;
    this.premultiplyAlpha = false;
    this.flipY = true;
    this.userData = {};
    this.version = 0;
  }
  get source() { return { data: this.image }; }
  set needsUpdate(value) {
    if (!value) return;
    this.version++;
    this.onUpdate?.(this);
  }
  updateMatrix() {
    const { offset, repeat, rotation, center } = this;
    this.matrix.setUvTransform(offset.x, offset.y, repeat.x, repeat.y, rotation, center.x, center.y);
  }
  clone() { return new this.constructor().copy(this); }
  copy(source) {
    const { offset, repeat, center, matrix } = this;
    const { id, uuid } = this;
    const { _listeners, _file, ...rest } = source;
    Object.assign(this, rest, { id, uuid, offset, repeat, center, matrix });
    this._file = _file;
    offset.copy(source.offset);
    repeat.copy(source.repeat);
    center.copy(source.center);
    matrix.copy(source.matrix);
    this.userData = { ...source.userData };
    return this;
  }
  dispose() { this.dispatchEvent({ type: "dispose" }); }
}
Texture.prototype.isTexture = true;

export class DataTexture extends Texture {
  constructor(data = null, width = 1, height = 1, format, type, mapping, wrapS, wrapT, magFilter = NearestFilter,
    minFilter = NearestFilter, anisotropy, colorSpace) {
    super(null, mapping, wrapS, wrapT, magFilter, minFilter, format, type, anisotropy, colorSpace);
    this.image = { data, width, height };
    this.generateMipmaps = false;
    this.flipY = false;
  }
}
DataTexture.prototype.isDataTexture = true;

export class CanvasTexture extends Texture {
  constructor(canvas, ...rest) {
    super(canvas, ...rest);
    this.needsUpdate = true;
  }
}
CanvasTexture.prototype.isCanvasTexture = true;

let materials = 0;
export class Material extends EventDispatcher {
  constructor() {
    super();
    this.id = materials++;
    this.uuid = MathUtils.generateUUID();
    this.name = "";
    this.type = this.constructor.name;
    this.color = new Color(0xffffff);
    this.opacity = 1;
    this.transparent = false;
    this.alphaTest = 0;
    this.side = FrontSide;
    this.blending = NormalBlending;
    this.vertexColors = false;
    this.depthTest = true;
    this.depthWrite = true;
    this.colorWrite = true;
    this.fog = true;
    this.toneMapped = true;
    this.visible = true;
    this.polygonOffset = false;
    this.polygonOffsetFactor = this.polygonOffsetUnits = 0;
    this.stencilWrite = false;
    this.stencilRef = 0;
    this.stencilWriteMask = this.stencilFuncMask = 0xff;
    this.stencilFunc = AlwaysStencilFunc;
    this.stencilFail = this.stencilZFail = this.stencilZPass = KeepStencilOp;
    // Both sides are always drawn at once here.
    this.forceSinglePass = true;
    this.clippingPlanes = null;
    this.clipIntersection = this.clipShadows = false;
    this.wireframe = false;
    this.userData = {};
    this.version = 0;
  }
  set needsUpdate(value) { if (value) this.version++; }
  setValues(values) {
    for (const [name, value] of Object.entries(values ?? {})) {
      const own = this[name];
      if (value === undefined) warnOnce(`${this.type}: \`${name}\` is undefined`);
      else if (own === undefined && !(name in this)) warnOnce(`${this.type} has no \`${name}\``);
      else if (own?.isColor) own.set(value);
      else if (own?.isVector2 || own?.isVector3) own.copy(value);
      else this[name] = value;
    }
    return this;
  }
  clone() { return new this.constructor().copy(this); }
  copy(source) {
    for (const [name, value] of Object.entries(source)) {
      if (["id", "uuid", "version", "_listeners", "type", "onBeforeCompile", "customProgramCacheKey"].includes(name)) continue;
      if (value?.isColor || value?.isVector2) this[name] = value.clone();
      else if (name === "clippingPlanes") this[name] = value?.map((plane) => plane.clone()) ?? null;
      else if (name === "userData") this.userData = { ...value };
      else this[name] = value;
    }
    return this;
  }
  dispose() { this.dispatchEvent({ type: "dispose" }); }
  /** Pages put their own here, to change the shader of a usual material. */
  onBeforeCompile() {}
  customProgramCacheKey() { return this.onBeforeCompile.toString(); }
}
Material.prototype.isMaterial = true;

const images = ["map", "alphaMap", "aoMap", "lightMap", "envMap", "bumpMap", "normalMap", "displacementMap", "emissiveMap"];

/** Makes a kind of material. `usual` gives the values it starts with. */
function kind(name, usual, Base = Material) {
  const made = {
    [name]: class extends Base {
      constructor(values) {
        super();
        Object.assign(this, usual());
        this.type = name;
        // Kinds made from this one set theirs before the values of the page.
        if (values) this.setValues(values);
      }
    },
  }[name];
  made.prototype[`is${name}`] = true;
  return made;
}
const none = (names) => Object.fromEntries(names.map((name) => [name, null]));
const surface = () => ({
  ...none(images),
  aoMapIntensity: 1,
  lightMapIntensity: 1,
  bumpScale: 1,
  normalMapType: 0,
  normalScale: new Vector2(1, 1),
  displacementScale: 1,
  displacementBias: 0,
  emissive: new Color(0x000000),
  emissiveIntensity: 1,
  envMapIntensity: 1,
  flatShading: false,
  wireframeLinewidth: 1,
});

export const MeshBasicMaterial = kind("MeshBasicMaterial", () => ({
  ...none(images), aoMapIntensity: 1, reflectivity: 1, wireframeLinewidth: 1,
}));
export const MeshLambertMaterial = kind("MeshLambertMaterial", () => ({ ...surface(), reflectivity: 1 }));
export const MeshPhongMaterial = kind("MeshPhongMaterial", () => ({
  ...surface(), specular: new Color(0x111111), shininess: 30, specularMap: null, reflectivity: 1,
}));
export const MeshStandardMaterial = kind("MeshStandardMaterial", () => ({
  ...surface(), roughness: 1, metalness: 0, roughnessMap: null, metalnessMap: null,
}));
export const MeshPhysicalMaterial = kind("MeshPhysicalMaterial", () => ({
  clearcoat: 0, clearcoatRoughness: 0, clearcoatMap: null, clearcoatNormalMap: null, sheen: 0, sheenRoughness: 1,
  sheenColor: new Color(0x000000), transmission: 0, transmissionMap: null, thickness: 0, thicknessMap: null, ior: 1.5,
  attenuationDistance: Infinity, attenuationColor: new Color(1, 1, 1), iridescence: 0, iridescenceIOR: 1.3,
  specularIntensity: 1, specularColor: new Color(1, 1, 1), anisotropy: 0, anisotropyRotation: 0, dispersion: 0,
  reflectivity: 0.5,
}), MeshStandardMaterial);
export const MeshToonMaterial = kind("MeshToonMaterial", () => ({ ...surface(), gradientMap: null }));
export const MeshNormalMaterial = kind("MeshNormalMaterial", surface);
export const MeshMatcapMaterial = kind("MeshMatcapMaterial", () => ({ ...surface(), matcap: null }));
/** Only say that the shadow of a thing follows its shader, see `customDepthMaterial`. */
export const MeshDepthMaterial = kind("MeshDepthMaterial", () => ({ ...surface(), depthPacking: BasicDepthPacking }));
export const MeshDistanceMaterial = kind("MeshDistanceMaterial", surface);
export const LineBasicMaterial = kind("LineBasicMaterial", () => ({ linewidth: 1, linecap: "round", linejoin: "round", map: null }));
export const LineDashedMaterial = kind("LineDashedMaterial", () => ({ scale: 1, dashSize: 3, gapSize: 1 }), LineBasicMaterial);
export const PointsMaterial = kind("PointsMaterial", () => ({ map: null, alphaMap: null, size: 1, sizeAttenuation: true }));
export const SpriteMaterial = kind("SpriteMaterial", () => ({
  map: null, alphaMap: null, rotation: 0, sizeAttenuation: true, transparent: true,
}));

// ------------------------------------------------------------ what is shown

/** The corners of triangle `i`, moved with the bones if there are any. */
function corner(mesh, index, to) {
  to.fromBufferAttribute(mesh.geometry.attributes.position, index);
  return mesh.isSkinnedMesh ? mesh.applyBoneTransform(index, to) : to;
}

function rayOf(raycaster, matrix) {
  const ray = raycaster.ray.clone().applyMatrix4(about.copy(matrix).invert());
  return ray;
}

/** The first corners of the triangles that a ray meets, or `false` if each has to be looked at here. */
function trianglesOn({ origin: o, direction: d }, position, index, total, start, end, side) {
  const points = position._points;
  if (!points || !Number.isFinite(end)) return false;
  const back = side === BackSide ? -1 : side === FrontSide ? 1 : 0;
  return $engine.shapes("ray", [points, index?.array ?? null], [position.count, total, start, end, back, o.x, o.y, o.z, d.x, d.y, d.z])
    || rayHere(position, index, start, end, back, o, d);
}

/** So many triangles share a box, and at least so many a shape must have for it. */
const TOGETHER = 16, MANY = 64;
/** How much larger a box is than its triangles (a share of its size), so that rounding never hides one. */
const ROOM = 1e-5;
const kept = new WeakMap();

/** Boxes around every few triangles of a shape that rays look at again and again, six numbers each. A ray that misses
 * one needs no look at its triangles. `null` for the first ray, for which making them would take longer. */
function boxesOf(position, index, points) {
  const triangles = Math.floor((index ? index.count : position.count) / 3);
  if (triangles < MANY) return null;
  let own = kept.get(position);
  const order = index ? index.array : null, version = index ? index.version : 0;
  if (!own || own.points !== points || own.order !== order || own.moved !== position.version || own.version !== version || own.triangles !== triangles) {
    own = { points, order, moved: position.version, version, triangles, boxes: null };
    kept.set(position, own);
    return null;
  }
  if (own.boxes) return own.boxes;
  const count = Math.ceil(triangles / TOGETHER), boxes = own.boxes = new Float64Array(count * 6);
  for (let n = 0; n < count; n++) {
    const from = n * TOGETHER * 3, to = Math.min(triangles * 3, from + TOGETHER * 3);
    for (let axis = 0; axis < 3; axis++) {
      let low = Infinity, high = -Infinity;
      for (let i = from; i < to; i++) {
        const value = points[(order ? order[i] : i) * 3 + axis];
        if (value < low) low = value;
        if (value > high) high = value;
      }
      const room = (Math.abs(low) + Math.abs(high)) * ROOM + 1e-9;
      boxes[n * 6 + axis] = low - room;
      boxes[n * 6 + axis + 3] = high + room;
    }
  }
  return boxes;
}

/** The same where JavaScript is compiled. Most triangles are missed, so this makes nothing for them.
 * It is `intersectTriangle` of `math.js`. */
function rayHere(position, index, start, end, back, o, d) {
  if (index && (index.normalized || index.itemSize !== 1)) return false;
  const points = position._points, order = index ? index.array : null;
  const ox = o.x, oy = o.y, oz = o.z, dx = d.x, dy = d.y, dz = d.z;
  const boxes = start % 3 === 0 ? boxesOf(position, index, points) : null;
  const ix = 1 / dx, iy = 1 / dy, iz = 1 / dz, step = TOGETHER * 3;
  const met = [];
  for (let i = start; i < end - 2; i += 3) {
    if (boxes && (i % step === 0 || i === start)) {
      const n = Math.floor(i / step) * 6;
      const x1 = (boxes[n] - ox) * ix, x2 = (boxes[n + 3] - ox) * ix;
      const y1 = (boxes[n + 1] - oy) * iy, y2 = (boxes[n + 4] - oy) * iy;
      const z1 = (boxes[n + 2] - oz) * iz, z2 = (boxes[n + 5] - oz) * iz;
      const enters = Math.max(0, Math.min(x1, x2), Math.min(y1, y2), Math.min(z1, z2));
      const leaves = Math.min(Math.max(x1, x2), Math.max(y1, y2), Math.max(z1, z2));
      // Not a number (along a side of the box) counts as met.
      if (leaves < enters) {
        i = (n / 6 + 1) * step - 3;
        continue;
      }
    }
    let a = i, b = i + 1, c = i + 2;
    if (order) {
      a = order[a];
      b = order[b];
      c = order[c];
    }
    if (back < 0) {
      const last = a;
      a = c;
      c = last;
    }
    a *= 3;
    b *= 3;
    c *= 3;
    const ax = points[a], ay = points[a + 1], az = points[a + 2];
    const e1x = points[b] - ax, e1y = points[b + 1] - ay, e1z = points[b + 2] - az;
    const e2x = points[c] - ax, e2y = points[c + 1] - ay, e2z = points[c + 2] - az;
    const px = dy * e2z - dz * e2y, py = dz * e2x - dx * e2z, pz = dx * e2y - dy * e2x;
    const all = e1x * px + e1y * py + e1z * pz;
    if ((back === 0 ? Math.abs(all) : all) < 1e-12) continue;
    const sx = ox - ax, sy = oy - ay, sz = oz - az;
    const u = (sx * px + sy * py + sz * pz) / all;
    if (u < 0 || u > 1) continue;
    const qx = sy * e1z - sz * e1y, qy = sz * e1x - sx * e1z, qz = sx * e1y - sy * e1x;
    const v = (dx * qx + dy * qy + dz * qz) / all;
    if (v < 0 || u + v > 1 || (e2x * qx + e2y * qy + e2z * qz) / all < 0) continue;
    met.push(i);
  }
  return met;
}

/** Whether a ray passes a ball that is moved by a matrix. Most do, so this makes no object. */
function passes({ origin: o, direction: d }, { center: c, radius }, { elements: e }) {
  if (radius < 0) return true;
  const w = 1 / (e[3] * c.x + e[7] * c.y + e[11] * c.z + e[15]);
  const x = (e[0] * c.x + e[4] * c.y + e[8] * c.z + e[12]) * w - o.x;
  const y = (e[1] * c.x + e[5] * c.y + e[9] * c.z + e[13]) * w - o.y;
  const z = (e[2] * c.x + e[6] * c.y + e[10] * c.z + e[14]) * w - o.z;
  const along = Math.max(0, x * d.x + y * d.y + z * d.z);
  const large = Math.max(e[0] * e[0] + e[1] * e[1] + e[2] * e[2], e[4] * e[4] + e[5] * e[5] + e[6] * e[6], e[8] * e[8] + e[9] * e[9] + e[10] * e[10]);
  return (x - d.x * along) ** 2 + (y - d.y * along) ** 2 + (z - d.z * along) ** 2 > large * radius * radius;
}

export class Mesh extends Object3D {
  constructor(geometry = new BufferGeometry(), material = new MeshBasicMaterial()) {
    super();
    this.type = "Mesh";
    this.geometry = geometry;
    this.material = material;
    this.morphTargetInfluences = undefined;
    this.count = 1;
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.material = Array.isArray(source.material) ? [...source.material] : source.material;
    this.geometry = source.geometry;
    return this;
  }
  updateMorphTargets() {}
  getVertexPosition(index, to) { return corner(this, index, to); }
  raycast(raycaster, found) { this._raycast(raycaster, found, this.matrixWorld); }
  _raycast(raycaster, found, matrix, more) {
    const { geometry, material } = this;
    const position = geometry.attributes.position;
    if (!material || !position) return;
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    const { center, radius } = geometry.boundingSphere;
    // Bones can move it out of where it was made.
    if (passes(raycaster.ray, { center, radius: this.isSkinnedMesh ? radius * 3 : radius }, matrix)) return;
    const ray = rayOf(raycaster, matrix);
    const { index, groups, drawRange } = geometry;
    const total = index ? index.count : position.count;
    const several = Array.isArray(material);
    const parts = several ? groups : [{ start: 0, count: Infinity, materialIndex: 0 }];
    const [a, b, c, point] = [new Vector3(), new Vector3(), new Vector3(), new Vector3()];
    for (const part of parts) {
      const own = several ? material[part.materialIndex] : material;
      if (!own) continue;
      const start = Math.max(part.start, drawRange.start);
      const end = Math.min(total, part.start + part.count, drawRange.start + drawRange.count);
      const met = this.isSkinnedMesh ? false : trianglesOn(ray, position, index, total, start, end, own.side);
      const many = met ? met.length : Math.ceil((end - start - 2) / 3);
      for (let n = 0; n < many; n++) {
        const i = met ? met[n] : start + n * 3;
        const at = [0, 1, 2].map((k) => (index ? index.getX(i + k) : i + k));
        corner(this, at[0], a);
        corner(this, at[1], b);
        corner(this, at[2], c);
        const hit = own.side === BackSide
          ? ray.intersectTriangle(c, b, a, true, point)
          : ray.intersectTriangle(a, b, c, own.side === FrontSide, point);
        if (!hit) continue;
        const world = point.clone().applyMatrix4(matrix);
        const distance = raycaster.ray.origin.distanceTo(world);
        if (distance < raycaster.near || distance > raycaster.far) continue;
        const normal = Triangle.getNormal(a, b, c, new Vector3());
        if (normal.dot(ray.direction) > 0) normal.negate();
        const result = {
          distance,
          point: world,
          object: this,
          faceIndex: Math.floor(i / 3),
          face: { a: at[0], b: at[1], c: at[2], normal, materialIndex: part.materialIndex },
          ...more,
        };
        const { uv } = geometry.attributes;
        if (uv) {
          const share = Triangle.getBarycoord(point, a, b, c, new Vector3());
          const [p, q, r] = at.map((k) => new Vector2(uv.getX(k), uv.getY(k)));
          result.uv = p.multiplyScalar(share.x).addScaledVector(q, share.y).addScaledVector(r, share.z);
        }
        found.push(result);
      }
    }
  }
}
Mesh.prototype.isMesh = true;

export class InstancedMesh extends Mesh {
  constructor(geometry, material, count) {
    super(geometry, material);
    this.instanceMatrix = new InstancedBufferAttribute(new Float32Array(count * 16), 16);
    this.instanceColor = null;
    this.count = count;
    this.boundingBox = null;
    this.boundingSphere = null;
    for (let i = 0; i < count; i++) this.setMatrixAt(i, new Matrix4());
  }
  getMatrixAt(index, matrix) { matrix.fromArray(this.instanceMatrix.array, index * 16); }
  setMatrixAt(index, matrix) { matrix.toArray(this.instanceMatrix.array, index * 16); }
  getColorAt(index, color) {
    if (this.instanceColor) color.fromArray(this.instanceColor.array, index * 3);
    else color.set(1, 1, 1);
  }
  setColorAt(index, color) {
    this.instanceColor ??= new InstancedBufferAttribute(new Float32Array(this.instanceMatrix.count * 3).fill(1), 3);
    color.toArray(this.instanceColor.array, index * 3);
  }
  computeBoundingBox() {
    this.boundingBox = new Box3();
    if (!this.geometry.boundingBox) this.geometry.computeBoundingBox();
    const matrix = new Matrix4();
    for (let i = 0; i < this.count; i++) {
      this.getMatrixAt(i, matrix);
      this.boundingBox.union(this.geometry.boundingBox.clone().applyMatrix4(matrix));
    }
  }
  computeBoundingSphere() {
    this.computeBoundingBox();
    this.boundingSphere = this.boundingBox.getBoundingSphere(new Sphere());
  }
  raycast(raycaster, found) {
    const matrix = new Matrix4();
    for (let instanceId = 0; instanceId < this.count; instanceId++) {
      this.getMatrixAt(instanceId, matrix);
      this._raycast(raycaster, found, matrix.premultiply(this.matrixWorld), { instanceId });
    }
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.instanceMatrix.copy(source.instanceMatrix);
    this.instanceColor = source.instanceColor?.clone() ?? null;
    this.count = source.count;
    return this;
  }
  clone(deep) { return new this.constructor(this.geometry, this.material, this.instanceMatrix.count).copy(this, deep); }
  dispose() { this.dispatchEvent({ type: "dispose" }); }
}
InstancedMesh.prototype.isInstancedMesh = true;

export class Bone extends Object3D {
  constructor() {
    super();
    this.type = "Bone";
  }
}
Bone.prototype.isBone = true;

export class Skeleton {
  constructor(bones = [], boneInverses = []) {
    this.uuid = MathUtils.generateUUID();
    this.bones = [...bones];
    this.boneInverses = [...boneInverses];
    if (!boneInverses.length) this.calculateInverses();
  }
  calculateInverses() {
    this.boneInverses = this.bones.map((bone) => {
      bone.updateWorldMatrix(true, false);
      return bone.matrixWorld.clone().invert();
    });
  }
  pose() {
    this.bones.forEach((bone, i) => bone.matrixWorld.copy(this.boneInverses[i]).invert());
    for (const bone of this.bones) {
      if (bone.parent?.isBone) bone.matrix.copy(bone.parent.matrixWorld).invert().multiply(bone.matrixWorld);
      else bone.matrix.copy(bone.matrixWorld);
      bone.matrix.decompose(bone.position, bone.quaternion, bone.scale);
    }
  }
  update() {}
  clone() { return new Skeleton(this.bones, this.boneInverses); }
  getBoneByName(name) { return this.bones.find((bone) => bone.name === name); }
  dispose() {}
}

export class SkinnedMesh extends Mesh {
  constructor(geometry, material) {
    super(geometry, material);
    this.type = "SkinnedMesh";
    this.bindMode = "attached";
    this.bindMatrix = new Matrix4();
    this.bindMatrixInverse = new Matrix4();
    this.skeleton = null;
  }
  bind(skeleton, matrix) {
    this.skeleton = skeleton;
    if (matrix === undefined) {
      this.updateWorldMatrix(true, false);
      skeleton.calculateInverses();
      matrix = this.matrixWorld;
    }
    this.bindMatrix.copy(matrix);
    this.bindMatrixInverse.copy(matrix).invert();
  }
  updateMatrixWorld(force) {
    super.updateMatrixWorld(force);
    if (this.bindMode === "attached") this.bindMatrixInverse.copy(this.matrixWorld).invert();
    else this.bindMatrixInverse.copy(this.bindMatrix).invert();
  }
  pose() { this.skeleton.pose(); }
  normalizeSkinWeights() {}
  applyBoneTransform(index, vector) {
    const { skinIndex, skinWeight } = this.geometry.attributes;
    const from = vector.clone().applyMatrix4(this.bindMatrix);
    vector.set(0, 0, 0);
    for (let i = 0; i < 4; i++) {
      const share = skinWeight.getComponent(index, i);
      if (share === 0) continue;
      const bone = skinIndex.getComponent(index, i);
      about.multiplyMatrices(this.skeleton.bones[bone].matrixWorld, this.skeleton.boneInverses[bone]);
      vector.addScaledVector(place.copy(from).applyMatrix4(about), share);
    }
    return vector.applyMatrix4(this.bindMatrixInverse);
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.bindMode = source.bindMode;
    this.bindMatrix.copy(source.bindMatrix);
    this.bindMatrixInverse.copy(source.bindMatrixInverse);
    this.skeleton = source.skeleton;
    return this;
  }
}
SkinnedMesh.prototype.isSkinnedMesh = true;

export class Line extends Object3D {
  constructor(geometry = new BufferGeometry(), material = new LineBasicMaterial()) {
    super();
    this.type = "Line";
    this.geometry = geometry;
    this.material = material;
  }
  computeLineDistances() { return this; }
  copy(source, deep) {
    super.copy(source, deep);
    this.material = source.material;
    this.geometry = source.geometry;
    return this;
  }
  /** Pairs of numbers of points, one pair for each piece. */
  _pieces() {
    const { index, attributes: { position }, drawRange } = this.geometry;
    const end = Math.min(index ? index.count : position?.count ?? 0, drawRange.start + drawRange.count);
    const at = (i) => (index ? index.getX(i) : i);
    const pairs = [];
    const step = this.isLineSegments ? 2 : 1;
    for (let i = drawRange.start; i + 1 < end; i += step) pairs.push(at(i), at(i + 1));
    if (this.isLineLoop && end - drawRange.start > 2) pairs.push(at(end - 1), at(drawRange.start));
    return pairs;
  }
  raycast(raycaster, found) {
    const { position } = this.geometry.attributes;
    const pairs = this._pieces();
    const reach = raycaster.params.Line.threshold;
    for (let i = 0; i < pairs.length; i += 2) {
      const [a, b] = [pairs[i], pairs[i + 1]].map((k) => new Vector3().fromBufferAttribute(position, k).applyMatrix4(this.matrixWorld));
      const [near, point] = [new Vector3(), new Vector3()];
      if (raycaster.ray.distanceSqToSegment(a, b, near, point) > reach * reach) continue;
      const distance = raycaster.ray.origin.distanceTo(near);
      if (distance >= raycaster.near && distance <= raycaster.far) found.push({ distance, point, index: i, object: this });
    }
  }
}
Line.prototype.isLine = true;

export class LineSegments extends Line {
  constructor(geometry, material) {
    super(geometry, material);
    this.type = "LineSegments";
  }
}
LineSegments.prototype.isLineSegments = true;

export class LineLoop extends Line {
  constructor(geometry, material) {
    super(geometry, material);
    this.type = "LineLoop";
  }
}
LineLoop.prototype.isLineLoop = true;

export class Points extends Object3D {
  constructor(geometry = new BufferGeometry(), material = new PointsMaterial()) {
    super();
    this.type = "Points";
    this.geometry = geometry;
    this.material = material;
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.material = source.material;
    this.geometry = source.geometry;
    return this;
  }
  raycast(raycaster, found) {
    const { position } = this.geometry.attributes;
    const reach = raycaster.params.Points.threshold;
    for (let index = 0; index < (position?.count ?? 0); index++) {
      const own = new Vector3().fromBufferAttribute(position, index).applyMatrix4(this.matrixWorld);
      const point = raycaster.ray.closestPointToPoint(own, new Vector3());
      const distanceToRay = point.distanceTo(own);
      if (distanceToRay > reach) continue;
      const distance = raycaster.ray.origin.distanceTo(point);
      if (distance < raycaster.near || distance > raycaster.far) continue;
      found.push({ distance, distanceToRay, point, index, object: this });
    }
  }
}
Points.prototype.isPoints = true;

const square = new BufferGeometry();
square.setIndex([0, 1, 2, 0, 2, 3]);
square.setAttribute("position", new Float32BufferAttribute([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0], 3));
square.setAttribute("normal", new Float32BufferAttribute([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1], 3));
square.setAttribute("uv", new Float32BufferAttribute([0, 0, 1, 0, 1, 1, 0, 1], 2));

export class Sprite extends Object3D {
  constructor(material = new SpriteMaterial()) {
    super();
    this.type = "Sprite";
    this.geometry = square;
    this.material = material;
    this.center = new Vector2(0.5, 0.5);
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.center.copy(source.center);
    this.material = source.material;
    return this;
  }
  /** Where the square is, so that it faces the camera. */
  _facing(camera, to) {
    const e = this.matrixWorld.elements;
    size.setFromMatrixScale(this.matrixWorld);
    camera.matrixWorld.decompose(new Vector3(), turn, new Vector3());
    const own = new Matrix4().makeRotationZ(this.material.rotation ?? 0);
    to.makeRotationFromQuaternion(turn).multiply(own).scale(size);
    const middle = new Vector3(0.5 - this.center.x, 0.5 - this.center.y, 0).applyMatrix4(to);
    return to.setPosition(e[12] + middle.x, e[13] + middle.y, e[14] + middle.z);
  }
  raycast(raycaster, found) {
    if (!raycaster.camera) {
      console.error("to find sprites, set `raycaster.camera`, or use setFromCamera");
      return;
    }
    const matrix = this._facing(raycaster.camera, new Matrix4());
    const [a, b, c, d] = [0, 1, 2, 3].map((i) => new Vector3().fromBufferAttribute(square.attributes.position, i).applyMatrix4(matrix));
    const point = new Vector3();
    if (!raycaster.ray.intersectTriangle(a, b, c, false, point) && !raycaster.ray.intersectTriangle(a, c, d, false, point)) return;
    const distance = raycaster.ray.origin.distanceTo(point);
    if (distance < raycaster.near || distance > raycaster.far) return;
    found.push({ distance, point, face: null, object: this });
  }
}
Sprite.prototype.isSprite = true;

export class LOD extends Object3D {
  constructor() {
    super();
    this.type = "LOD";
    this.levels = [];
    this.autoUpdate = true;
    this._level = 0;
  }
  addLevel(object, distance = 0, hysteresis = 0) {
    distance = Math.abs(distance);
    const at = this.levels.findIndex((level) => distance < level.distance);
    this.levels.splice(at === -1 ? this.levels.length : at, 0, { object, distance, hysteresis });
    this.add(object);
    return this;
  }
  getCurrentLevel() { return this._level; }
  getObjectForDistance(distance) {
    return this.levels.findLast((level) => distance >= level.distance)?.object ?? this.levels[0]?.object ?? null;
  }
  update(camera) {
    if (this.levels.length < 2) return;
    const far = place.setFromMatrixPosition(camera.matrixWorld).distanceTo(size.setFromMatrixPosition(this.matrixWorld));
    const shown = this.getObjectForDistance(far / (camera.zoom || 1));
    this.levels.forEach((level, i) => {
      level.object.visible = level.object === shown;
      if (level.object === shown) this._level = i;
    });
  }
  copy(source) {
    super.copy(source, false);
    source.levels.forEach((level) => this.addLevel(level.object.clone(), level.distance, level.hysteresis));
    return this;
  }
}
LOD.prototype.isLOD = true;

// ------------------------------------------------------------------- cameras

export class Camera extends Object3D {
  constructor() {
    super();
    this.type = "Camera";
    this.coordinateSystem = WebGLCoordinateSystem;
    this.matrixWorldInverse = new Matrix4();
    this.projectionMatrix = new Matrix4();
    this.projectionMatrixInverse = new Matrix4();
  }
  getWorldDirection(to) { return super.getWorldDirection(to).negate(); }
  updateMatrixWorld(force) {
    super.updateMatrixWorld(force);
    this.matrixWorldInverse.copy(this.matrixWorld).invert();
  }
  updateWorldMatrix(parents, children) {
    super.updateWorldMatrix(parents, children);
    this.matrixWorldInverse.copy(this.matrixWorld).invert();
  }
  copy(source, deep) {
    super.copy(source, deep);
    this.matrixWorldInverse.copy(source.matrixWorldInverse);
    this.projectionMatrix.copy(source.projectionMatrix);
    this.projectionMatrixInverse.copy(source.projectionMatrixInverse);
    return this;
  }
}
Camera.prototype.isCamera = true;

export class PerspectiveCamera extends Camera {
  constructor(fov = 50, aspect = 1, near = 0.1, far = 2000) {
    super();
    Object.assign(this, { type: "PerspectiveCamera", fov, aspect, near, far, zoom: 1, focus: 10, filmGauge: 35, filmOffset: 0, view: null });
    this.updateProjectionMatrix();
  }
  getEffectiveFOV() { return MathUtils.RAD2DEG * 2 * Math.atan(Math.tan((MathUtils.DEG2RAD * this.fov) / 2) / this.zoom); }
  setFocalLength(length) {
    this.fov = MathUtils.RAD2DEG * 2 * Math.atan(this.getFilmHeight() / 2 / length);
    this.updateProjectionMatrix();
  }
  getFocalLength() { return this.getFilmHeight() / 2 / Math.tan((MathUtils.DEG2RAD * this.fov) / 2); }
  getFilmHeight() { return this.filmGauge / Math.max(this.aspect, 1); }
  updateProjectionMatrix() {
    const top = (this.near * Math.tan((MathUtils.DEG2RAD * this.fov) / 2)) / this.zoom;
    const right = top * this.aspect;
    this.projectionMatrix.makePerspective(-right, right, top, -top, this.near, this.far);
    this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
    this._shown = { fov: this.fov, near: this.near, far: this.far, zoom: this.zoom, aspect: this.aspect };
  }
  copy(source, deep) {
    super.copy(source, deep);
    for (const name of ["fov", "aspect", "near", "far", "zoom", "focus", "filmGauge", "filmOffset", "_shown"]) this[name] = source[name];
    return this;
  }
}
PerspectiveCamera.prototype.isPerspectiveCamera = true;

export class OrthographicCamera extends Camera {
  constructor(left = -1, right = 1, top = 1, bottom = -1, near = 0.1, far = 2000) {
    super();
    Object.assign(this, { type: "OrthographicCamera", left, right, top, bottom, near, far, zoom: 1, view: null });
    this.updateProjectionMatrix();
  }
  updateProjectionMatrix() {
    const { left, right, top, bottom, near, far, zoom } = this;
    const [x, y] = [(right + left) / 2, (top + bottom) / 2];
    const [w, h] = [(right - left) / 2 / zoom, (top - bottom) / 2 / zoom];
    this.projectionMatrix.makeOrthographic(x - w, x + w, y + h, y - h, near, far);
    this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
    this._shown = { height: h * 2, near, far, x, y, aspect: w / h };
  }
  copy(source, deep) {
    super.copy(source, deep);
    for (const name of ["left", "right", "top", "bottom", "near", "far", "zoom", "_shown"]) this[name] = source[name];
    return this;
  }
}
OrthographicCamera.prototype.isOrthographicCamera = true;

// -------------------------------------------------------------------- lights

export class Light extends Object3D {
  constructor(color, intensity = 1) {
    super();
    this.type = "Light";
    this.color = new Color(color);
    this.intensity = intensity;
  }
  dispose() {}
  copy(source, deep) {
    super.copy(source, deep);
    for (const [name, value] of Object.entries(source)) {
      if (value?.isColor) this[name].copy(value);
      else if (typeof value === "number" && name !== "id" && name !== "_own") this[name] = value;
    }
    if (source.target) this.target = source.target.clone();
    return this;
  }
}
Light.prototype.isLight = true;

function withShadow(light, camera) {
  light.shadow = {
    camera, intensity: 1, bias: 0, normalBias: 0, radius: 1, blurSamples: 8, map: null, autoUpdate: true,
    needsUpdate: false, mapSize: new Vector2(512, 512),
  };
}

export class AmbientLight extends Light {
  constructor(color, intensity) {
    super(color, intensity);
    this.type = "AmbientLight";
  }
}
AmbientLight.prototype.isAmbientLight = true;

export class HemisphereLight extends Light {
  constructor(sky, ground, intensity) {
    super(sky, intensity);
    this.type = "HemisphereLight";
    this.position.copy(Object3D.DEFAULT_UP);
    this.groundColor = new Color(ground);
  }
}
HemisphereLight.prototype.isHemisphereLight = true;

export class DirectionalLight extends Light {
  constructor(color, intensity) {
    super(color, intensity);
    this.type = "DirectionalLight";
    this.position.copy(Object3D.DEFAULT_UP);
    this.target = new Object3D();
    withShadow(this, new OrthographicCamera(-5, 5, 5, -5, 0.5, 500));
  }
}
DirectionalLight.prototype.isDirectionalLight = true;

export class PointLight extends Light {
  constructor(color, intensity, distance = 0, decay = 2) {
    super(color, intensity);
    this.type = "PointLight";
    this.distance = distance;
    this.decay = decay;
    withShadow(this, new PerspectiveCamera(90, 1, 0.5, 500));
  }
  get power() { return this.intensity * 4 * Math.PI; }
  set power(value) { this.intensity = value / (4 * Math.PI); }
}
PointLight.prototype.isPointLight = true;

export class SpotLight extends Light {
  constructor(color, intensity, distance = 0, angle = Math.PI / 3, penumbra = 0, decay = 2) {
    super(color, intensity);
    this.type = "SpotLight";
    this.position.copy(Object3D.DEFAULT_UP);
    Object.assign(this, { distance, angle, penumbra, decay, map: null });
    this.target = new Object3D();
    withShadow(this, new PerspectiveCamera(50, 1, 0.5, 500));
  }
  get power() { return this.intensity * Math.PI; }
  set power(value) { this.intensity = value / Math.PI; }
}
SpotLight.prototype.isSpotLight = true;

export class RectAreaLight extends Light {
  constructor(color, intensity, width = 10, height = 10) {
    super(color, intensity);
    this.type = "RectAreaLight";
    this.width = width;
    this.height = height;
  }
}
RectAreaLight.prototype.isRectAreaLight = true;

// ------------------------------------------------------------ time, picking

export class Clock {
  constructor(autoStart = true) {
    Object.assign(this, { autoStart, startTime: 0, oldTime: 0, elapsedTime: 0, running: false });
  }
  start() {
    this.startTime = this.oldTime = performance.now();
    this.elapsedTime = 0;
    this.running = true;
  }
  stop() {
    this.getElapsedTime();
    this.running = false;
    this.autoStart = false;
  }
  getElapsedTime() {
    this.getDelta();
    return this.elapsedTime;
  }
  getDelta() {
    if (this.autoStart && !this.running) {
      this.start();
      return 0;
    }
    if (!this.running) return 0;
    const now = performance.now();
    const passed = (now - this.oldTime) / 1000;
    this.oldTime = now;
    this.elapsedTime += passed;
    return passed;
  }
}

export class Timer {
  constructor() {
    Object.assign(this, { _last: undefined, _delta: 0, _elapsed: 0, _scale: 1 });
  }
  connect() {}
  disconnect() {}
  dispose() {}
  getDelta() { return this._delta; }
  getElapsed() { return this._elapsed; }
  getTimescale() { return this._scale; }
  setTimescale(scale) {
    this._scale = scale;
    return this;
  }
  reset() {
    this._last = performance.now();
    return this;
  }
  update(now = performance.now()) {
    this._delta = this._last === undefined ? 0 : ((now - this._last) / 1000) * this._scale;
    this._last = now;
    this._elapsed += this._delta;
    return this;
  }
}

export class Raycaster {
  constructor(origin, direction, near = 0, far = Infinity) {
    this.ray = new Ray(origin, direction);
    this.near = near;
    this.far = far;
    this.camera = null;
    this.layers = new Layers();
    this.params = { Mesh: {}, Line: { threshold: 1 }, LOD: {}, Points: { threshold: 1 }, Sprite: {} };
  }
  set(origin, direction) { this.ray.set(origin, direction); }
  setFromCamera(at, camera) {
    this.camera = camera;
    const { origin, direction } = this.ray;
    if (camera.isPerspectiveCamera) {
      origin.setFromMatrixPosition(camera.matrixWorld);
      direction.set(at.x, at.y, 0.5).unproject(camera).sub(origin).normalize();
    } else {
      origin.set(at.x, at.y, (camera.near + camera.far) / (camera.near - camera.far)).unproject(camera);
      direction.set(0, 0, -1).transformDirection(camera.matrixWorld);
    }
  }
  intersectObject(object, deep = true, found = []) {
    this._look(object, deep, found);
    return found.sort((a, b) => a.distance - b.distance);
  }
  intersectObjects(objects, deep = true, found = []) {
    objects.forEach((object) => this._look(object, deep, found));
    return found.sort((a, b) => a.distance - b.distance);
  }
  _look(object, deep, found) {
    const goesOn = !object.layers.test(this.layers) || object.raycast(this, found) !== false;
    if (deep && goesOn) object.children.forEach((child) => this._look(child, true, found));
  }
}

export { Vector4 };
