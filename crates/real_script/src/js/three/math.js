// Numbers, vectors, matrices and colors, with the names that three.js has.

export const DEG2RAD = Math.PI / 180;
export const RAD2DEG = 180 / Math.PI;

const { sqrt, sin, cos, abs, min, max, floor, ceil, round, trunc, atan2, asin, acos } = Math;
const clamp = (value, low, high) => max(low, min(high, value));

let seed = 1234567;
let uuids = 0;
/** The parts of a UUID behind the first one. */
const uuidEnd = [4, 3, 3, 12].map((length, at) => {
  const digits = Math.floor(Math.random() * 16 ** length).toString(16).padStart(length, "0");
  return `-${["", "4", "a", ""][at]}${digits}`;
}).join("");
export const MathUtils = {
  DEG2RAD,
  RAD2DEG,
  clamp,
  lerp: (a, b, t) => (1 - t) * a + t * b,
  inverseLerp: (a, b, value) => (a === b ? 0 : (value - a) / (b - a)),
  mapLinear: (x, a1, a2, b1, b2) => b1 + ((x - a1) * (b2 - b1)) / (a2 - a1),
  damp: (x, y, lambda, dt) => MathUtils.lerp(x, y, 1 - Math.exp(-lambda * dt)),
  euclideanModulo: (n, m) => ((n % m) + m) % m,
  pingpong: (x, length = 1) => length - abs(MathUtils.euclideanModulo(x, length * 2) - length),
  smoothstep(x, low, high) {
    const t = clamp((x - low) / (high - low), 0, 1);
    return t * t * (3 - 2 * t);
  },
  smootherstep(x, low, high) {
    const t = clamp((x - low) / (high - low), 0, 1);
    return t * t * t * (t * (t * 6 - 15) + 10);
  },
  randInt: (low, high) => low + floor(Math.random() * (high - low + 1)),
  randFloat: (low, high) => low + Math.random() * (high - low),
  randFloatSpread: (range) => range * (0.5 - Math.random()),
  seededRandom(start) {
    if (start !== undefined) seed = start;
    let t = (seed += 0x6d2b79f5);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  },
  degToRad: (degrees) => degrees * DEG2RAD,
  radToDeg: (radians) => radians * RAD2DEG,
  isPowerOfTwo: (value) => (value & (value - 1)) === 0 && value !== 0,
  ceilPowerOfTwo: (value) => 2 ** ceil(Math.log2(value)),
  floorPowerOfTwo: (value) => 2 ** floor(Math.log2(value)),
  // Unique within one run of the game, which is all that it is used for. Every object
  // gets one, so what is random in it is only made once.
  generateUUID: () => (++uuids).toString(16).padStart(8, "0") + uuidEnd,
};

/** What Vector2, Vector3 and Vector4 have in common. */
function vector(type, parts) {
  const each = (run) => parts.map(run).join(" ");
  const add = (name, args, body) => {
    // Written out for every part, because loops over names are far slower.
    Object.defineProperty(type.prototype, name, {
      value: new Function("tools", `"use strict"; return function ${name}(${args}) { ${body} }`)(tools),
      writable: true,
      configurable: true,
    });
  };
  const tools = { clamp, MathUtils };
  const all = (expression) => each((p) => `this.${p} = ${expression(p)};`) + " return this;";
  add("set", parts.join(), parts[2] === "z" && parts.length === 3
    ? "if (z === undefined) z = this.z; this.x = x; this.y = y; this.z = z; return this;"
    : all((p) => p));
  add("setScalar", "s", all(() => "s"));
  add("copy", "v", type.name === "Vector4"
    ? "this.x = v.x; this.y = v.y; this.z = v.z; this.w = v.w === undefined ? 1 : v.w; return this;"
    : all((p) => `v.${p}`));
  add("clone", "", `return new this.constructor(${parts.map((p) => `this.${p}`).join()});`);
  add("add", "v", all((p) => `this.${p} + v.${p}`));
  add("addScalar", "s", all((p) => `this.${p} + s`));
  add("addVectors", "a, b", all((p) => `a.${p} + b.${p}`));
  add("addScaledVector", "v, s", all((p) => `this.${p} + v.${p} * s`));
  add("sub", "v", all((p) => `this.${p} - v.${p}`));
  add("subScalar", "s", all((p) => `this.${p} - s`));
  add("subVectors", "a, b", all((p) => `a.${p} - b.${p}`));
  add("multiply", "v", all((p) => `this.${p} * v.${p}`));
  add("multiplyScalar", "s", all((p) => `this.${p} * s`));
  add("multiplyVectors", "a, b", all((p) => `a.${p} * b.${p}`));
  add("divide", "v", all((p) => `this.${p} / v.${p}`));
  add("divideScalar", "s", all((p) => `this.${p} / s`));
  add("min", "v", all((p) => `Math.min(this.${p}, v.${p})`));
  add("max", "v", all((p) => `Math.max(this.${p}, v.${p})`));
  add("clamp", "a, b", all((p) => `tools.clamp(this.${p}, a.${p}, b.${p})`));
  add("clampScalar", "a, b", all((p) => `tools.clamp(this.${p}, a, b)`));
  add("clampLength", "a, b", "const l = this.length(); return this.divideScalar(l || 1).multiplyScalar(tools.clamp(l, a, b));");
  for (const name of ["floor", "ceil", "round"]) add(name, "", all((p) => `Math.${name}(this.${p})`));
  add("roundToZero", "", all((p) => `Math.trunc(this.${p})`));
  add("negate", "", all((p) => `-this.${p}`));
  add("random", "", all(() => "Math.random()"));
  add("lerp", "v, t", all((p) => `this.${p} + (v.${p} - this.${p}) * t`));
  add("lerpVectors", "a, b, t", all((p) => `a.${p} + (b.${p} - a.${p}) * t`));
  const sum = (part) => parts.map(part).join(" + ");
  add("dot", "v", `return ${sum((p) => `this.${p} * v.${p}`)};`);
  add("lengthSq", "", `return ${sum((p) => `this.${p} * this.${p}`)};`);
  add("length", "", `return Math.sqrt(${sum((p) => `this.${p} * this.${p}`)});`);
  add("manhattanLength", "", `return ${sum((p) => `Math.abs(this.${p})`)};`);
  add("normalize", "", "return this.divideScalar(this.length() || 1);");
  add("setLength", "l", "return this.normalize().multiplyScalar(l);");
  add("equals", "v", `return ${parts.map((p) => `v.${p} === this.${p}`).join(" && ")};`);
  add("distanceTo", "v", "return Math.sqrt(this.distanceToSquared(v));");
  add("distanceToSquared", "v", `return ${sum((p) => `(this.${p} - v.${p}) ** 2`)};`);
  add("manhattanDistanceTo", "v", `return ${sum((p) => `Math.abs(this.${p} - v.${p})`)};`);
  add("fromArray", "a, o = 0", parts.map((p, i) => `this.${p} = a[o + ${i}];`).join(" ") + " return this;");
  add("toArray", "a = [], o = 0", parts.map((p, i) => `a[o + ${i}] = this.${p};`).join(" ") + " return a;");
  const getters = ["getX", "getY", "getZ", "getW"];
  add("fromBufferAttribute", "a, i", parts.map((p, i) => `this.${p} = a.${getters[i]}(i);`).join(" ") + " return this;");
  add("setComponent", "i, v", `this[${JSON.stringify(parts)}[i]] = v; return this;`);
  add("getComponent", "i", `return this[${JSON.stringify(parts)}[i]];`);
  add("projectOnVector", "v", "const d = v.lengthSq(); return d === 0 ? this.setScalar(0) : this.copy(v).multiplyScalar(v.dot(this) / d);");
  add("angleTo", "v", "const d = Math.sqrt(this.lengthSq() * v.lengthSq()); return d === 0 ? Math.PI / 2 : Math.acos(tools.clamp(this.dot(v) / d, -1, 1));");
  parts.forEach((p) => add(`set${p.toUpperCase()}`, "v", `this.${p} = v; return this;`));
  type.prototype[Symbol.iterator] = function* () {
    for (const part of parts) yield this[part];
  };
}

export class Vector2 {
  constructor(x = 0, y = 0) {
    this.x = x;
    this.y = y;
  }
  get width() { return this.x; }
  set width(value) { this.x = value; }
  get height() { return this.y; }
  set height(value) { this.y = value; }
  cross(v) { return this.x * v.y - this.y * v.x; }
  angle() { return atan2(-this.y, -this.x) + Math.PI; }
  rotateAround(center, angle) {
    const [c, s] = [cos(angle), sin(angle)];
    const [x, y] = [this.x - center.x, this.y - center.y];
    return this.set(x * c - y * s + center.x, x * s + y * c + center.y);
  }
  applyMatrix3(m) {
    const { x, y } = this;
    const e = m.elements;
    return this.set(e[0] * x + e[3] * y + e[6], e[1] * x + e[4] * y + e[7]);
  }
}
Vector2.prototype.isVector2 = true;
vector(Vector2, ["x", "y"]);

export class Vector3 {
  constructor(x = 0, y = 0, z = 0) {
    this.x = x;
    this.y = y;
    this.z = z;
  }
  cross(v) { return this.crossVectors(this, v); }
  crossVectors(a, b) {
    const { x: ax, y: ay, z: az } = a;
    const { x: bx, y: by, z: bz } = b;
    this.x = ay * bz - az * by;
    this.y = az * bx - ax * bz;
    this.z = ax * by - ay * bx;
    return this;
  }
  applyEuler(euler) { return this.applyQuaternion(someTurn.setFromEuler(euler)); }
  applyAxisAngle(axis, angle) { return this.applyQuaternion(someTurn.setFromAxisAngle(axis, angle)); }
  applyMatrix3(m) {
    const { x, y, z } = this;
    const e = m.elements;
    this.x = e[0] * x + e[3] * y + e[6] * z;
    this.y = e[1] * x + e[4] * y + e[7] * z;
    this.z = e[2] * x + e[5] * y + e[8] * z;
    return this;
  }
  applyNormalMatrix(m) { return this.applyMatrix3(m).normalize(); }
  applyMatrix4(m) {
    const { x, y, z } = this;
    const e = m.elements;
    const w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
    this.x = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w;
    this.y = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w;
    this.z = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
    return this;
  }
  applyQuaternion(q) {
    const { x: vx, y: vy, z: vz } = this;
    const { x, y, z, w } = q;
    const tx = 2 * (y * vz - z * vy);
    const ty = 2 * (z * vx - x * vz);
    const tz = 2 * (x * vy - y * vx);
    this.x = vx + w * tx + y * tz - z * ty;
    this.y = vy + w * ty + z * tx - x * tz;
    this.z = vz + w * tz + x * ty - y * tx;
    return this;
  }
  transformDirection(m) {
    const { x, y, z } = this;
    const e = m.elements;
    this.x = e[0] * x + e[4] * y + e[8] * z;
    this.y = e[1] * x + e[5] * y + e[9] * z;
    this.z = e[2] * x + e[6] * y + e[10] * z;
    return this.normalize();
  }
  project(camera) {
    return this.applyMatrix4(camera.matrixWorldInverse).applyMatrix4(camera.projectionMatrix);
  }
  unproject(camera) {
    return this.applyMatrix4(camera.projectionMatrixInverse).applyMatrix4(camera.matrixWorld);
  }
  projectOnPlane(normal) { return this.sub(someVector.copy(this).projectOnVector(normal)); }
  reflect(normal) { return this.sub(someVector.copy(normal).multiplyScalar(2 * this.dot(normal))); }
  setFromSpherical(s) { return this.setFromSphericalCoords(s.radius, s.phi, s.theta); }
  setFromSphericalCoords(radius, phi, theta) {
    const flat = sin(phi) * radius;
    return this.set(flat * sin(theta), cos(phi) * radius, flat * cos(theta));
  }
  setFromCylindrical(c) { return this.setFromCylindricalCoords(c.radius, c.theta, c.y); }
  setFromCylindricalCoords(radius, theta, y) { return this.set(radius * sin(theta), y, radius * cos(theta)); }
  setFromMatrixPosition(m) { return this.fromArray(m.elements, 12); }
  setFromMatrixColumn(m, index) { return this.fromArray(m.elements, index * 4); }
  setFromMatrix3Column(m, index) { return this.fromArray(m.elements, index * 3); }
  setFromMatrixScale(m) {
    const e = m.elements;
    return this.set(
      sqrt(e[0] * e[0] + e[1] * e[1] + e[2] * e[2]),
      sqrt(e[4] * e[4] + e[5] * e[5] + e[6] * e[6]),
      sqrt(e[8] * e[8] + e[9] * e[9] + e[10] * e[10]),
    );
  }
  setFromEuler(e) { return this.set(e.x, e.y, e.z); }
  setFromColor(c) { return this.set(c.r, c.g, c.b); }
  randomDirection() {
    const angle = Math.random() * Math.PI * 2;
    const up = Math.random() * 2 - 1;
    const flat = sqrt(1 - up * up);
    return this.set(flat * cos(angle), up, flat * sin(angle));
  }
}
Vector3.prototype.isVector3 = true;
vector(Vector3, ["x", "y", "z"]);

export class Vector4 {
  constructor(x = 0, y = 0, z = 0, w = 1) {
    this.x = x;
    this.y = y;
    this.z = z;
    this.w = w;
  }
  applyMatrix4(m) {
    const { x, y, z, w } = this;
    const e = m.elements;
    return this.set(
      e[0] * x + e[4] * y + e[8] * z + e[12] * w,
      e[1] * x + e[5] * y + e[9] * z + e[13] * w,
      e[2] * x + e[6] * y + e[10] * z + e[14] * w,
      e[3] * x + e[7] * y + e[11] * z + e[15] * w,
    );
  }
}
Vector4.prototype.isVector4 = true;
vector(Vector4, ["x", "y", "z", "w"]);

/** Tells its owner about changes, as the rotation of an object does. */
class Watched {
  _onChange(run) {
    this._onChangeCallback = run;
    return this;
  }
}
Watched.prototype._onChangeCallback = () => {};
function watch(type, names) {
  for (const name of names) {
    Object.defineProperty(type.prototype, name, {
      get: new Function(`return this._${name};`),
      set: new Function("value", `this._${name} = value; this._onChangeCallback();`),
    });
  }
}

export class Quaternion extends Watched {
  constructor(x = 0, y = 0, z = 0, w = 1) {
    super();
    this._x = x;
    this._y = y;
    this._z = z;
    this._w = w;
  }
  set(x, y, z, w) {
    this._x = x;
    this._y = y;
    this._z = z;
    this._w = w;
    this._onChangeCallback();
    return this;
  }
  clone() { return new this.constructor(this._x, this._y, this._z, this._w); }
  copy(q) { return this.set(q.x, q.y, q.z, q.w); }
  identity() { return this.set(0, 0, 0, 1); }
  setFromEuler(euler, update = true) {
    const { _x: x, _y: y, _z: z, _order: order } = euler;
    const [c1, c2, c3] = [cos(x / 2), cos(y / 2), cos(z / 2)];
    const [s1, s2, s3] = [sin(x / 2), sin(y / 2), sin(z / 2)];
    // Three turns after each other. Only the signs differ with the order.
    const sign = (...orders) => (orders.includes(order) ? 1 : -1);
    this._x = s1 * c2 * c3 + sign("XYZ", "YXZ", "YZX") * c1 * s2 * s3;
    this._y = c1 * s2 * c3 + sign("ZXY", "ZYX", "YZX") * s1 * c2 * s3;
    this._z = c1 * c2 * s3 + sign("XYZ", "ZXY", "XZY") * s1 * s2 * c3;
    this._w = c1 * c2 * c3 + sign("YXZ", "ZYX", "XZY") * s1 * s2 * s3;
    if (update) this._onChangeCallback();
    return this;
  }
  setFromAxisAngle(axis, angle) {
    const s = sin(angle / 2);
    return this.set(axis.x * s, axis.y * s, axis.z * s, cos(angle / 2));
  }
  setFromRotationMatrix(m) {
    const e = m.elements;
    const [m11, m12, m13, m21, m22, m23, m31, m32, m33] = [e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]];
    const trace = m11 + m22 + m33;
    if (trace > 0) {
      const s = 0.5 / sqrt(trace + 1);
      return this.set((m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s);
    }
    if (m11 > m22 && m11 > m33) {
      const s = 2 * sqrt(1 + m11 - m22 - m33);
      return this.set(0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s);
    }
    if (m22 > m33) {
      const s = 2 * sqrt(1 + m22 - m11 - m33);
      return this.set((m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s);
    }
    const s = 2 * sqrt(1 + m33 - m11 - m22);
    return this.set((m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s);
  }
  setFromUnitVectors(from, to) {
    const r = from.dot(to) + 1;
    if (r < 1e-8) {
      // Opposite ways: around anything that stands on them.
      return (abs(from.x) > abs(from.z) ? this.set(-from.y, from.x, 0, 0) : this.set(0, -from.z, from.y, 0)).normalize();
    }
    return this.set(
      from.y * to.z - from.z * to.y,
      from.z * to.x - from.x * to.z,
      from.x * to.y - from.y * to.x,
      r,
    ).normalize();
  }
  angleTo(q) { return 2 * acos(abs(clamp(this.dot(q), -1, 1))); }
  rotateTowards(q, step) {
    const angle = this.angleTo(q);
    return angle === 0 ? this : this.slerp(q, min(1, step / angle));
  }
  invert() { return this.conjugate(); }
  conjugate() { return this.set(-this._x, -this._y, -this._z, this._w); }
  dot(q) { return this._x * q._x + this._y * q._y + this._z * q._z + this._w * q._w; }
  lengthSq() { return this.dot(this); }
  length() { return sqrt(this.dot(this)); }
  normalize() {
    const length = this.length();
    if (length === 0) return this.identity();
    return this.set(this._x / length, this._y / length, this._z / length, this._w / length);
  }
  multiply(q) { return this.multiplyQuaternions(this, q); }
  premultiply(q) { return this.multiplyQuaternions(q, this); }
  multiplyQuaternions(a, b) {
    const { _x: ax, _y: ay, _z: az, _w: aw } = a;
    const { _x: bx, _y: by, _z: bz, _w: bw } = b;
    return this.set(
      ax * bw + aw * bx + ay * bz - az * by,
      ay * bw + aw * by + az * bx - ax * bz,
      az * bw + aw * bz + ax * by - ay * bx,
      aw * bw - ax * bx - ay * by - az * bz,
    );
  }
  slerp(q, t) {
    if (t <= 0) return this;
    if (t >= 1) return this.copy(q);
    let { _x: x, _y: y, _z: z, _w: w } = q;
    let part = this.dot(q);
    if (part < 0) [x, y, z, w, part] = [-x, -y, -z, -w, -part];
    let [a, b] = [1 - t, t];
    if (part < 0.9995) {
      const angle = acos(part);
      const s = sin(angle);
      [a, b] = [sin(a * angle) / s, sin(b * angle) / s];
    }
    this.set(this._x * a + x * b, this._y * a + y * b, this._z * a + z * b, this._w * a + w * b);
    return part < 0.9995 ? this : this.normalize();
  }
  slerpQuaternions(a, b, t) { return this.copy(a).slerp(b, t); }
  random() {
    const [a, b, c] = [Math.random() * 2 * Math.PI, Math.random() * 2 * Math.PI, Math.random()];
    const [r, s] = [sqrt(1 - c), sqrt(c)];
    return this.set(r * sin(a), r * cos(a), s * sin(b), s * cos(b));
  }
  equals(q) { return q._x === this._x && q._y === this._y && q._z === this._z && q._w === this._w; }
  fromArray(a, o = 0) { return this.set(a[o], a[o + 1], a[o + 2], a[o + 3]); }
  toArray(a = [], o = 0) {
    [a[o], a[o + 1], a[o + 2], a[o + 3]] = [this._x, this._y, this._z, this._w];
    return a;
  }
  fromBufferAttribute(a, i) { return this.set(a.getX(i), a.getY(i), a.getZ(i), a.getW(i)); }
  *[Symbol.iterator]() { yield* [this._x, this._y, this._z, this._w]; }
}
Quaternion.prototype.isQuaternion = true;
watch(Quaternion, ["x", "y", "z", "w"]);

const someTurn = new Quaternion();
const someVector = new Vector3();

export class Euler extends Watched {
  constructor(x = 0, y = 0, z = 0, order = "XYZ") {
    super();
    this._x = x;
    this._y = y;
    this._z = z;
    this._order = order;
  }
  set(x, y, z, order = this._order) {
    this._x = x;
    this._y = y;
    this._z = z;
    this._order = order;
    this._onChangeCallback();
    return this;
  }
  clone() { return new this.constructor(this._x, this._y, this._z, this._order); }
  copy(e) { return this.set(e._x, e._y, e._z, e._order); }
  setFromRotationMatrix(m, order = this._order, update = true) {
    const e = m.elements;
    const [m11, m12, m13, m21, m22, m23, m31, m32, m33] = [e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]];
    const turn = (value) => asin(clamp(value, -1, 1));
    const flat = (value) => abs(value) < 0.9999999;
    let [x, y, z] = [0, 0, 0];
    switch (order) {
      case "XYZ":
        y = turn(m13);
        [x, z] = flat(m13) ? [atan2(-m23, m33), atan2(-m12, m11)] : [atan2(m32, m22), 0];
        break;
      case "YXZ":
        x = turn(-m23);
        [y, z] = flat(m23) ? [atan2(m13, m33), atan2(m21, m22)] : [atan2(-m31, m11), 0];
        break;
      case "ZXY":
        x = turn(m32);
        [y, z] = flat(m32) ? [atan2(-m31, m33), atan2(-m12, m22)] : [0, atan2(m21, m11)];
        break;
      case "ZYX":
        y = turn(-m31);
        [x, z] = flat(m31) ? [atan2(m32, m33), atan2(m21, m11)] : [0, atan2(-m12, m22)];
        break;
      case "YZX":
        z = turn(m21);
        [x, y] = flat(m21) ? [atan2(-m23, m22), atan2(-m31, m11)] : [0, atan2(m13, m33)];
        break;
      case "XZY":
        z = turn(-m12);
        [x, y] = flat(m12) ? [atan2(m32, m22), atan2(m13, m11)] : [atan2(-m23, m33), 0];
        break;
      default:
        throw new Error(`there is no order of turns named ${order}`);
    }
    [this._x, this._y, this._z, this._order] = [x, y, z, order];
    if (update) this._onChangeCallback();
    return this;
  }
  setFromQuaternion(q, order, update) {
    return this.setFromRotationMatrix(someMatrix.makeRotationFromQuaternion(q), order, update);
  }
  setFromVector3(v, order) { return this.set(v.x, v.y, v.z, order); }
  reorder(order) { return this.setFromQuaternion(new Quaternion().setFromEuler(this), order); }
  equals(e) { return e._x === this._x && e._y === this._y && e._z === this._z && e._order === this._order; }
  fromArray(a) { return this.set(a[0], a[1], a[2], a[3]); }
  toArray(a = [], o = 0) {
    [a[o], a[o + 1], a[o + 2], a[o + 3]] = [this._x, this._y, this._z, this._order];
    return a;
  }
  *[Symbol.iterator]() { yield* [this._x, this._y, this._z, this._order]; }
}
Euler.prototype.isEuler = true;
Euler.DEFAULT_ORDER = "XYZ";
watch(Euler, ["x", "y", "z", "order"]);

export class Matrix3 {
  constructor(...numbers) {
    this.elements = [1, 0, 0, 0, 1, 0, 0, 0, 1];
    if (numbers.length) this.set(...numbers);
  }
  /** Row by row, but kept column by column. */
  set(a, b, c, d, e, f, g, h, i) {
    this.elements = [a, d, g, b, e, h, c, f, i];
    return this;
  }
  identity() { return this.set(1, 0, 0, 0, 1, 0, 0, 0, 1); }
  copy(m) {
    this.elements = [...m.elements];
    return this;
  }
  clone() { return new this.constructor().copy(this); }
  setFromMatrix4(m) {
    const e = m.elements;
    return this.set(e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]);
  }
  multiply(m) { return this.multiplyMatrices(this, m); }
  premultiply(m) { return this.multiplyMatrices(m, this); }
  multiplyMatrices(a, b) {
    const [x, y, to] = [a.elements, b.elements, []];
    for (let c = 0; c < 3; c++) {
      for (let r = 0; r < 3; r++) {
        to.push(x[r] * y[c * 3] + x[r + 3] * y[c * 3 + 1] + x[r + 6] * y[c * 3 + 2]);
      }
    }
    this.elements = to;
    return this;
  }
  multiplyScalar(s) {
    this.elements = this.elements.map((e) => e * s);
    return this;
  }
  determinant() {
    const [a, b, c, d, e, f, g, h, i] = this.elements;
    return a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
  }
  invert() {
    const [a, b, c, d, e, f, g, h, i] = this.elements;
    const all = this.determinant();
    if (all === 0) return this.set(0, 0, 0, 0, 0, 0, 0, 0, 0);
    this.elements = [
      e * i - f * h, c * h - b * i, b * f - c * e,
      f * g - d * i, a * i - c * g, c * d - a * f,
      d * h - e * g, b * g - a * h, a * e - b * d,
    ].map((value) => value / all);
    return this;
  }
  transpose() { return this.set(...this.elements); }
  getNormalMatrix(m) { return this.setFromMatrix4(m).invert().transpose(); }
  setUvTransform(tx, ty, sx, sy, rotation, cx, cy) {
    const [c, s] = [cos(rotation), sin(rotation)];
    return this.set(
      sx * c, sx * s, -sx * (c * cx + s * cy) + cx + tx,
      -sy * s, sy * c, -sy * (-s * cx + c * cy) + cy + ty,
      0, 0, 1,
    );
  }
  fromArray(a, o = 0) {
    for (let i = 0; i < 9; i++) this.elements[i] = a[o + i];
    return this;
  }
  toArray(a = [], o = 0) {
    this.elements.forEach((e, i) => (a[o + i] = e));
    return a;
  }
  equals(m) { return this.elements.every((e, i) => e === m.elements[i]); }
}
Matrix3.prototype.isMatrix3 = true;

/** The same in the engine, on computers. It says no to what is not a plain list of numbers. */
const native = $engine.maths;

export class Matrix4 {
  constructor(...numbers) {
    this.elements = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    if (numbers.length) this.set(...numbers);
  }
  /** Row by row, but kept column by column. */
  set(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p) {
    const t = this.elements;
    t[0] = a; t[4] = b; t[8] = c; t[12] = d;
    t[1] = e; t[5] = f; t[9] = g; t[13] = h;
    t[2] = i; t[6] = j; t[10] = k; t[14] = l;
    t[3] = m; t[7] = n; t[11] = o; t[15] = p;
    return this;
  }
  identity() { return this.set(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1); }
  clone() { return new this.constructor().copy(this); }
  copy(m) {
    if (native !== undefined && native.copy(this.elements, m.elements)) return this;
    return this.fromArray(m.elements);
  }
  copyPosition(m) { return this.setPosition(m.elements[12], m.elements[13], m.elements[14]); }
  setFromMatrix3(m) {
    const e = m.elements;
    return this.set(e[0], e[3], e[6], 0, e[1], e[4], e[7], 0, e[2], e[5], e[8], 0, 0, 0, 0, 1);
  }
  extractBasis(x, y, z) {
    x.setFromMatrixColumn(this, 0);
    y.setFromMatrixColumn(this, 1);
    z.setFromMatrixColumn(this, 2);
    return this;
  }
  makeBasis(x, y, z) { return this.set(x.x, y.x, z.x, 0, x.y, y.y, z.y, 0, x.z, y.z, z.z, 0, 0, 0, 0, 1); }
  extractRotation(m) {
    const [x, y, z] = [new Vector3(), new Vector3(), new Vector3()];
    m.extractBasis(x, y, z);
    return this.makeBasis(x.normalize(), y.normalize(), z.normalize());
  }
  makeRotationFromEuler(euler) { return this.makeRotationFromQuaternion(someTurn.setFromEuler(euler)); }
  makeRotationFromQuaternion(q) { return this.compose(zero, q, one); }
  /** Turns +Z from the target to the eye, as cameras look along -Z. */
  lookAt(eye, target, up) {
    const z = new Vector3().subVectors(eye, target);
    if (z.lengthSq() === 0) z.z = 1;
    z.normalize();
    const x = new Vector3().crossVectors(up, z);
    if (x.lengthSq() === 0) {
      if (abs(up.z) === 1) z.x += 0.0001;
      else z.z += 0.0001;
      x.crossVectors(up, z.normalize());
    }
    x.normalize();
    const y = new Vector3().crossVectors(z, x);
    const t = this.elements;
    t[0] = x.x; t[4] = y.x; t[8] = z.x;
    t[1] = x.y; t[5] = y.y; t[9] = z.y;
    t[2] = x.z; t[6] = y.z; t[10] = z.z;
    return this;
  }
  multiply(m) { return this.multiplyMatrices(this, m); }
  premultiply(m) { return this.multiplyMatrices(m, this); }
  multiplyMatrices(a, b) {
    const x = a.elements;
    const y = b.elements;
    const t = this.elements;
    if (native !== undefined && native.multiply(t, x, y)) return this;
    const x0 = x[0], x1 = x[1], x2 = x[2], x3 = x[3], x4 = x[4], x5 = x[5], x6 = x[6], x7 = x[7];
    const x8 = x[8], x9 = x[9], x10 = x[10], x11 = x[11], x12 = x[12], x13 = x[13], x14 = x[14], x15 = x[15];
    for (let at = 0; at < 16; at += 4) {
      const p = y[at], q = y[at + 1], r = y[at + 2], s = y[at + 3];
      t[at] = x0 * p + x4 * q + x8 * r + x12 * s;
      t[at + 1] = x1 * p + x5 * q + x9 * r + x13 * s;
      t[at + 2] = x2 * p + x6 * q + x10 * r + x14 * s;
      t[at + 3] = x3 * p + x7 * q + x11 * r + x15 * s;
    }
    return this;
  }
  multiplyScalar(s) {
    for (let i = 0; i < 16; i++) this.elements[i] *= s;
    return this;
  }
  determinant() {
    const e = this.elements;
    const a = e[0] * e[5] - e[1] * e[4], b = e[0] * e[6] - e[2] * e[4], c = e[0] * e[7] - e[3] * e[4];
    const d = e[1] * e[6] - e[2] * e[5], f = e[1] * e[7] - e[3] * e[5], g = e[2] * e[7] - e[3] * e[6];
    const h = e[8] * e[13] - e[9] * e[12], i = e[8] * e[14] - e[10] * e[12], j = e[8] * e[15] - e[11] * e[12];
    const k = e[9] * e[14] - e[10] * e[13], l = e[9] * e[15] - e[11] * e[13], m = e[10] * e[15] - e[11] * e[14];
    return a * m - b * l + c * k + d * j - f * i + g * h;
  }
  transpose() { return this.set(...this.elements); }
  setPosition(x, y, z) {
    if (typeof x === "object") ({ x, y, z } = x);
    this.elements[12] = x;
    this.elements[13] = y;
    this.elements[14] = z;
    return this;
  }
  invert() {
    const e = this.elements;
    if (native !== undefined && native.invert(e)) return this;
    const a = e[0] * e[5] - e[1] * e[4], b = e[0] * e[6] - e[2] * e[4], c = e[0] * e[7] - e[3] * e[4];
    const d = e[1] * e[6] - e[2] * e[5], f = e[1] * e[7] - e[3] * e[5], g = e[2] * e[7] - e[3] * e[6];
    const h = e[8] * e[13] - e[9] * e[12], i = e[8] * e[14] - e[10] * e[12], j = e[8] * e[15] - e[11] * e[12];
    const k = e[9] * e[14] - e[10] * e[13], l = e[9] * e[15] - e[11] * e[13], m = e[10] * e[15] - e[11] * e[14];
    const all = a * m - b * l + c * k + d * j - f * i + g * h;
    if (all === 0) return this.multiplyScalar(0);
    const s = 1 / all;
    return this.fromArray([
      (e[5] * m - e[6] * l + e[7] * k) * s, (e[2] * l - e[1] * m - e[3] * k) * s,
      (e[13] * g - e[14] * f + e[15] * d) * s, (e[10] * f - e[9] * g - e[11] * d) * s,
      (e[6] * j - e[4] * m - e[7] * i) * s, (e[0] * m - e[2] * j + e[3] * i) * s,
      (e[14] * c - e[12] * g - e[15] * b) * s, (e[8] * g - e[10] * c + e[11] * b) * s,
      (e[4] * l - e[5] * j + e[7] * h) * s, (e[1] * j - e[0] * l - e[3] * h) * s,
      (e[12] * f - e[13] * c + e[15] * a) * s, (e[9] * c - e[8] * f - e[11] * a) * s,
      (e[5] * i - e[4] * k - e[6] * h) * s, (e[0] * k - e[1] * i + e[2] * h) * s,
      (e[13] * b - e[12] * d - e[14] * a) * s, (e[8] * d - e[9] * b + e[10] * a) * s,
    ]);
  }
  scale(v) {
    const e = this.elements;
    for (let i = 0; i < 4; i++) {
      e[i] *= v.x;
      e[i + 4] *= v.y;
      e[i + 8] *= v.z;
    }
    return this;
  }
  getMaxScaleOnAxis() {
    const s = new Vector3().setFromMatrixScale(this);
    return max(s.x, s.y, s.z);
  }
  makeTranslation(x, y, z) {
    if (typeof x === "object") ({ x, y, z } = x);
    return this.set(1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z, 0, 0, 0, 1);
  }
  makeRotationX(angle) { return this.makeRotationAxis({ x: 1, y: 0, z: 0 }, angle); }
  makeRotationY(angle) { return this.makeRotationAxis({ x: 0, y: 1, z: 0 }, angle); }
  makeRotationZ(angle) { return this.makeRotationAxis({ x: 0, y: 0, z: 1 }, angle); }
  makeRotationAxis(axis, angle) { return this.makeRotationFromQuaternion(someTurn.setFromAxisAngle(axis, angle)); }
  makeScale(x, y, z) { return this.set(x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1); }
  makeShear(xy, xz, yx, yz, zx, zy) { return this.set(1, yx, zx, 0, xy, 1, zy, 0, xz, yz, 1, 0, 0, 0, 0, 1); }
  compose(position, q, scale) {
    const t = this.elements;
    const x = q._x, y = q._y, z = q._z, w = q._w;
    const x2 = x + x, y2 = y + y, z2 = z + z;
    const xx = x * x2, xy = x * y2, xz = x * z2, yy = y * y2, yz = y * z2, zz = z * z2;
    const wx = w * x2, wy = w * y2, wz = w * z2;
    const sx = scale.x, sy = scale.y, sz = scale.z;
    t[0] = (1 - yy - zz) * sx; t[1] = (xy + wz) * sx; t[2] = (xz - wy) * sx; t[3] = 0;
    t[4] = (xy - wz) * sy; t[5] = (1 - xx - zz) * sy; t[6] = (yz + wx) * sy; t[7] = 0;
    t[8] = (xz + wy) * sz; t[9] = (yz - wx) * sz; t[10] = (1 - xx - yy) * sz; t[11] = 0;
    t[12] = position.x; t[13] = position.y; t[14] = position.z; t[15] = 1;
    return this;
  }
  decompose(position, quaternion, scale) {
    position.setFromMatrixPosition(this);
    const size = new Vector3().setFromMatrixScale(this);
    if (this.determinant() < 0) size.x = -size.x;
    const turn = new Matrix4().copy(this).setPosition(0, 0, 0);
    quaternion.setFromRotationMatrix(turn.scale({ x: 1 / size.x, y: 1 / size.y, z: 1 / size.z }));
    scale.copy(size);
    return this;
  }
  makePerspective(left, right, top, bottom, near, far) {
    return this.set(
      (2 * near) / (right - left), 0, (right + left) / (right - left), 0,
      0, (2 * near) / (top - bottom), (top + bottom) / (top - bottom), 0,
      0, 0, -(far + near) / (far - near), (-2 * far * near) / (far - near),
      0, 0, -1, 0,
    );
  }
  makeOrthographic(left, right, top, bottom, near, far) {
    const [w, h, d] = [right - left, top - bottom, far - near];
    return this.set(
      2 / w, 0, 0, -(right + left) / w, 0, 2 / h, 0, -(top + bottom) / h,
      0, 0, -2 / d, -(far + near) / d, 0, 0, 0, 1,
    );
  }
  equals(m) { return this.elements.every((e, i) => e === m.elements[i]); }
  fromArray(a, o = 0) {
    const t = this.elements;
    for (let i = 0; i < 16; i++) t[i] = a[o + i];
    return this;
  }
  toArray(a = [], o = 0) {
    for (let i = 0; i < 16; i++) a[o + i] = this.elements[i];
    return a;
  }
}
Matrix4.prototype.isMatrix4 = true;
const someMatrix = new Matrix4();
const zero = new Vector3();
const one = new Vector3(1, 1, 1);

// --------------------------------------------------------------------- shapes

export class Box2 {
  constructor(low = new Vector2(Infinity, Infinity), high = new Vector2(-Infinity, -Infinity)) {
    this.min = low;
    this.max = high;
  }
  set(low, high) {
    this.min.copy(low);
    this.max.copy(high);
    return this;
  }
  setFromPoints(points) {
    this.makeEmpty();
    points.forEach((point) => this.expandByPoint(point));
    return this;
  }
  makeEmpty() {
    this.min.setScalar(Infinity);
    this.max.setScalar(-Infinity);
    return this;
  }
  isEmpty() { return this.max.x < this.min.x || this.max.y < this.min.y; }
  copy(box) { return this.set(box.min, box.max); }
  clone() { return new this.constructor().copy(this); }
  getCenter(to) { return this.isEmpty() ? to.setScalar(0) : to.addVectors(this.min, this.max).multiplyScalar(0.5); }
  getSize(to) { return this.isEmpty() ? to.setScalar(0) : to.subVectors(this.max, this.min); }
  expandByPoint(point) {
    this.min.min(point);
    this.max.max(point);
    return this;
  }
  expandByScalar(s) {
    this.min.addScalar(-s);
    this.max.addScalar(s);
    return this;
  }
  containsPoint(p) { return p.x >= this.min.x && p.x <= this.max.x && p.y >= this.min.y && p.y <= this.max.y; }
  intersectsBox(b) { return b.max.x >= this.min.x && b.min.x <= this.max.x && b.max.y >= this.min.y && b.min.y <= this.max.y; }
}
Box2.prototype.isBox2 = true;

export class Box3 {
  constructor(low = new Vector3(Infinity, Infinity, Infinity), high = new Vector3(-Infinity, -Infinity, -Infinity)) {
    this.min = low;
    this.max = high;
  }
  set(low, high) {
    this.min.copy(low);
    this.max.copy(high);
    return this;
  }
  setFromArray(a) {
    this.makeEmpty();
    for (let i = 0; i < a.length; i += 3) this.expandByPoint(someVector.fromArray(a, i));
    return this;
  }
  setFromBufferAttribute(a) {
    this.makeEmpty();
    const all = a._points;
    if (!all) {
      for (let i = 0; i < a.count; i++) this.expandByPoint(someVector.fromBufferAttribute(a, i));
      return this;
    }
    const found = $engine.shapes("box", [all], [a.count]);
    if (found) {
      this.min.set(found[0], found[1], found[2]);
      this.max.set(found[3], found[4], found[5]);
      return this;
    }
    let { x: left, y: low, z: near } = this.min;
    let { x: right, y: high, z: far } = this.max;
    for (let i = 0, end = a.count * 3; i < end; i += 3) {
      const x = all[i], y = all[i + 1], z = all[i + 2];
      if (x < left) left = x;
      if (x > right) right = x;
      if (y < low) low = y;
      if (y > high) high = y;
      if (z < near) near = z;
      if (z > far) far = z;
    }
    this.min.set(left, low, near);
    this.max.set(right, high, far);
    return this;
  }
  setFromPoints(points) {
    this.makeEmpty();
    points.forEach((point) => this.expandByPoint(point));
    return this;
  }
  setFromCenterAndSize(center, size) {
    const half = size.clone().multiplyScalar(0.5);
    this.min.copy(center).sub(half);
    this.max.copy(center).add(half);
    return this;
  }
  setFromObject(object, precise) { return this.makeEmpty().expandByObject(object, precise); }
  clone() { return new this.constructor().copy(this); }
  copy(box) { return this.set(box.min, box.max); }
  makeEmpty() {
    this.min.setScalar(Infinity);
    this.max.setScalar(-Infinity);
    return this;
  }
  isEmpty() { return this.max.x < this.min.x || this.max.y < this.min.y || this.max.z < this.min.z; }
  getCenter(to) { return this.isEmpty() ? to.setScalar(0) : to.addVectors(this.min, this.max).multiplyScalar(0.5); }
  getSize(to) { return this.isEmpty() ? to.setScalar(0) : to.subVectors(this.max, this.min); }
  expandByPoint(point) {
    this.min.min(point);
    this.max.max(point);
    return this;
  }
  expandByVector(v) {
    this.min.sub(v);
    this.max.add(v);
    return this;
  }
  expandByScalar(s) {
    this.min.addScalar(-s);
    this.max.addScalar(s);
    return this;
  }
  expandByObject(object, precise = false) {
    object.updateWorldMatrix(false, false);
    const { geometry } = object;
    if (geometry) {
      const place = geometry.getAttribute("position");
      if (precise && place && !object.isInstancedMesh) {
        for (let i = 0; i < place.count; i++) {
          this.expandByPoint(new Vector3().fromBufferAttribute(place, i).applyMatrix4(object.matrixWorld));
        }
      } else {
        const own = object.computeBoundingBox ? object : geometry;
        if (!own.boundingBox) own.computeBoundingBox();
        this.union(own.boundingBox.clone().applyMatrix4(object.matrixWorld));
      }
    }
    object.children.forEach((child) => this.expandByObject(child, precise));
    return this;
  }
  containsPoint(p) {
    const { min: a, max: b } = this;
    return p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y && p.z >= a.z && p.z <= b.z;
  }
  containsBox(box) { return this.containsPoint(box.min) && this.containsPoint(box.max); }
  intersectsBox(box) {
    const { min: a, max: b } = this;
    const { min: c, max: d } = box;
    return d.x >= a.x && c.x <= b.x && d.y >= a.y && c.y <= b.y && d.z >= a.z && c.z <= b.z;
  }
  intersectsSphere(sphere) { return this.distanceToPoint(sphere.center) <= sphere.radius; }
  intersectsPlane(plane) {
    const reach = new Vector3().subVectors(this.max, this.min).multiplyScalar(0.5);
    const { x, y, z } = plane.normal;
    const middle = plane.distanceToPoint(this.getCenter(new Vector3()));
    return abs(middle) <= abs(x) * reach.x + abs(y) * reach.y + abs(z) * reach.z;
  }
  clampPoint(point, to) { return to.copy(point).clamp(this.min, this.max); }
  distanceToPoint(point) { return this.clampPoint(point, new Vector3()).distanceTo(point); }
  getBoundingSphere(to) {
    this.getCenter(to.center);
    to.radius = this.isEmpty() ? -1 : this.getSize(new Vector3()).length() / 2;
    return to;
  }
  intersect(box) {
    this.min.max(box.min);
    this.max.min(box.max);
    return this.isEmpty() ? this.makeEmpty() : this;
  }
  union(box) {
    this.min.min(box.min);
    this.max.max(box.max);
    return this;
  }
  applyMatrix4(m) {
    if (this.isEmpty()) return this;
    const [a, b] = [this.min.clone(), this.max.clone()];
    this.makeEmpty();
    for (let i = 0; i < 8; i++) {
      someVector.set(i & 1 ? b.x : a.x, i & 2 ? b.y : a.y, i & 4 ? b.z : a.z);
      this.expandByPoint(someVector.applyMatrix4(m));
    }
    return this;
  }
  translate(v) {
    this.min.add(v);
    this.max.add(v);
    return this;
  }
  equals(box) { return box.min.equals(this.min) && box.max.equals(this.max); }
}
Box3.prototype.isBox3 = true;

export class Sphere {
  constructor(center = new Vector3(), radius = -1) {
    this.center = center;
    this.radius = radius;
  }
  set(center, radius) {
    this.center.copy(center);
    this.radius = radius;
    return this;
  }
  setFromPoints(points, center) {
    if (center) this.center.copy(center);
    else new Box3().setFromPoints(points).getCenter(this.center);
    this.radius = sqrt(points.reduce((far, point) => max(far, this.center.distanceToSquared(point)), 0));
    return this;
  }
  copy(sphere) { return this.set(sphere.center, sphere.radius); }
  clone() { return new this.constructor().copy(this); }
  isEmpty() { return this.radius < 0; }
  makeEmpty() { return this.set(zero, -1); }
  containsPoint(point) { return point.distanceToSquared(this.center) <= this.radius ** 2; }
  distanceToPoint(point) { return point.distanceTo(this.center) - this.radius; }
  intersectsSphere(s) { return s.center.distanceToSquared(this.center) <= (this.radius + s.radius) ** 2; }
  intersectsBox(box) { return box.intersectsSphere(this); }
  intersectsPlane(plane) { return abs(plane.distanceToPoint(this.center)) <= this.radius; }
  getBoundingBox(to) { return to.set(this.center, this.center).expandByScalar(this.radius); }
  applyMatrix4(m) {
    this.center.applyMatrix4(m);
    this.radius *= m.getMaxScaleOnAxis();
    return this;
  }
  translate(v) {
    this.center.add(v);
    return this;
  }
  equals(s) { return s.center.equals(this.center) && s.radius === this.radius; }
}
Sphere.prototype.isSphere = true;

export class Plane {
  constructor(normal = new Vector3(1, 0, 0), constant = 0) {
    this.normal = normal;
    this.constant = constant;
  }
  set(normal, constant) {
    this.normal.copy(normal);
    this.constant = constant;
    return this;
  }
  setComponents(x, y, z, w) {
    this.normal.set(x, y, z);
    this.constant = w;
    return this;
  }
  setFromNormalAndCoplanarPoint(normal, point) { return this.set(normal, -point.dot(normal)); }
  setFromCoplanarPoints(a, b, c) {
    const normal = new Vector3().subVectors(c, b).cross(new Vector3().subVectors(a, b)).normalize();
    return this.setFromNormalAndCoplanarPoint(normal, a);
  }
  copy(plane) { return this.set(plane.normal, plane.constant); }
  clone() { return new this.constructor().copy(this); }
  normalize() {
    const length = this.normal.length();
    this.normal.divideScalar(length);
    this.constant /= length;
    return this;
  }
  negate() {
    this.constant = -this.constant;
    this.normal.negate();
    return this;
  }
  distanceToPoint(point) { return this.normal.dot(point) + this.constant; }
  distanceToSphere(sphere) { return this.distanceToPoint(sphere.center) - sphere.radius; }
  projectPoint(point, to) { return to.copy(point).addScaledVector(this.normal, -this.distanceToPoint(point)); }
  intersectLine(line, to) {
    const way = line.delta(new Vector3());
    const steep = this.normal.dot(way);
    if (steep === 0) return this.distanceToPoint(line.start) === 0 ? to.copy(line.start) : null;
    const t = -(line.start.dot(this.normal) + this.constant) / steep;
    return t < 0 || t > 1 ? null : to.copy(line.start).addScaledVector(way, t);
  }
  intersectsBox(box) { return box.intersectsPlane(this); }
  intersectsSphere(sphere) { return sphere.intersectsPlane(this); }
  coplanarPoint(to) { return to.copy(this.normal).multiplyScalar(-this.constant); }
  applyMatrix4(m) {
    const point = this.coplanarPoint(new Vector3()).applyMatrix4(m);
    this.normal.applyMatrix3(new Matrix3().getNormalMatrix(m)).normalize();
    this.constant = -point.dot(this.normal);
    return this;
  }
  translate(v) {
    this.constant -= v.dot(this.normal);
    return this;
  }
  equals(p) { return p.normal.equals(this.normal) && p.constant === this.constant; }
}
Plane.prototype.isPlane = true;

export class Line3 {
  constructor(start = new Vector3(), end = new Vector3()) {
    this.start = start;
    this.end = end;
  }
  set(start, end) {
    this.start.copy(start);
    this.end.copy(end);
    return this;
  }
  copy(line) { return this.set(line.start, line.end); }
  clone() { return new this.constructor().copy(this); }
  getCenter(to) { return to.addVectors(this.start, this.end).multiplyScalar(0.5); }
  delta(to) { return to.subVectors(this.end, this.start); }
  distance() { return this.start.distanceTo(this.end); }
  distanceSq() { return this.start.distanceToSquared(this.end); }
  at(t, to) { return this.delta(to).multiplyScalar(t).add(this.start); }
  closestPointToPointParameter(point, inside) {
    const way = this.delta(new Vector3());
    const t = way.dot(new Vector3().subVectors(point, this.start)) / way.lengthSq();
    return inside ? clamp(t, 0, 1) : t;
  }
  closestPointToPoint(point, inside, to) { return this.at(this.closestPointToPointParameter(point, inside), to); }
  applyMatrix4(m) {
    this.start.applyMatrix4(m);
    this.end.applyMatrix4(m);
    return this;
  }
}

export class Triangle {
  constructor(a = new Vector3(), b = new Vector3(), c = new Vector3()) {
    this.a = a;
    this.b = b;
    this.c = c;
  }
  static getNormal(a, b, c, to) {
    return to.subVectors(c, b).cross(new Vector3().subVectors(a, b)).normalize();
  }
  static getBarycoord(point, a, b, c, to) {
    const [v0, v1, v2] = [c, b, point].map((p) => new Vector3().subVectors(p, a));
    const [d00, d01, d02, d11, d12] = [v0.dot(v0), v0.dot(v1), v0.dot(v2), v1.dot(v1), v1.dot(v2)];
    const all = d00 * d11 - d01 * d01;
    if (all === 0) {
      to.set(0, 0, 0);
      return null;
    }
    const u = (d11 * d02 - d01 * d12) / all;
    const v = (d00 * d12 - d01 * d02) / all;
    return to.set(1 - u - v, v, u);
  }
  static containsPoint(point, a, b, c) {
    const part = Triangle.getBarycoord(point, a, b, c, new Vector3());
    return part !== null && part.x >= 0 && part.y >= 0 && part.x + part.y <= 1;
  }
  set(a, b, c) {
    this.a.copy(a);
    this.b.copy(b);
    this.c.copy(c);
    return this;
  }
  copy(t) { return this.set(t.a, t.b, t.c); }
  clone() { return new this.constructor().copy(this); }
  getArea() {
    return new Vector3().subVectors(this.c, this.b).cross(new Vector3().subVectors(this.a, this.b)).length() / 2;
  }
  getMidpoint(to) { return to.addVectors(this.a, this.b).add(this.c).multiplyScalar(1 / 3); }
  getNormal(to) { return Triangle.getNormal(this.a, this.b, this.c, to); }
  getPlane(to) { return to.setFromCoplanarPoints(this.a, this.b, this.c); }
  getBarycoord(point, to) { return Triangle.getBarycoord(point, this.a, this.b, this.c, to); }
  containsPoint(point) { return Triangle.containsPoint(point, this.a, this.b, this.c); }
}

export class Ray {
  constructor(origin = new Vector3(), direction = new Vector3(0, 0, -1)) {
    this.origin = origin;
    this.direction = direction;
  }
  set(origin, direction) {
    this.origin.copy(origin);
    this.direction.copy(direction);
    return this;
  }
  copy(ray) { return this.set(ray.origin, ray.direction); }
  clone() { return new this.constructor().copy(this); }
  at(t, to) { return to.copy(this.origin).addScaledVector(this.direction, t); }
  lookAt(v) {
    this.direction.copy(v).sub(this.origin).normalize();
    return this;
  }
  recast(t) {
    this.at(t, this.origin);
    return this;
  }
  closestPointToPoint(point, to) {
    const t = to.subVectors(point, this.origin).dot(this.direction);
    return t < 0 ? to.copy(this.origin) : this.at(t, to);
  }
  distanceToPoint(point) { return sqrt(this.distanceSqToPoint(point)); }
  distanceSqToPoint(point) { return this.closestPointToPoint(point, new Vector3()).distanceToSquared(point); }
  /** Also tells where on the ray and on the line they are closest. */
  distanceSqToSegment(a, b, onRay, onSegment) {
    const { origin, direction } = this;
    const way = new Vector3().subVectors(b, a);
    const from = new Vector3().subVectors(origin, a);
    const [ww, wd, wf, df] = [way.dot(way), way.dot(direction), way.dot(from), direction.dot(from)];
    const all = ww - wd * wd;
    let s = all > 1e-9 ? clamp((wf - wd * df) / all, 0, 1) : 0;
    const t = max(s * wd - df, 0);
    if (ww > 0) s = clamp((t * wd + wf) / ww, 0, 1);
    const [p, q] = [this.at(t, new Vector3()), new Vector3().copy(a).addScaledVector(way, s)];
    onRay?.copy(p);
    onSegment?.copy(q);
    return p.distanceToSquared(q);
  }
  intersectSphere(sphere, to) {
    const from = new Vector3().subVectors(sphere.center, this.origin);
    const middle = from.dot(this.direction);
    const off = from.dot(from) - middle * middle;
    const r2 = sphere.radius ** 2;
    if (off > r2) return null;
    const half = sqrt(r2 - off);
    if (middle + half < 0) return null;
    return this.at(middle - half < 0 ? middle + half : middle - half, to);
  }
  intersectsSphere(sphere) { return this.distanceSqToPoint(sphere.center) <= sphere.radius ** 2; }
  distanceToPlane(plane) {
    const steep = plane.normal.dot(this.direction);
    if (steep === 0) return plane.distanceToPoint(this.origin) === 0 ? 0 : null;
    const t = -(this.origin.dot(plane.normal) + plane.constant) / steep;
    return t >= 0 ? t : null;
  }
  intersectPlane(plane, to) {
    const t = this.distanceToPlane(plane);
    return t === null ? null : this.at(t, to);
  }
  intersectsPlane(plane) { return this.distanceToPlane(plane) !== null; }
  intersectBox(box, to) {
    let [near, far] = [-Infinity, Infinity];
    for (const axis of ["x", "y", "z"]) {
      const [from, way] = [this.origin[axis], this.direction[axis]];
      if (way === 0) {
        if (from < box.min[axis] || from > box.max[axis]) return null;
        continue;
      }
      const [a, b] = [(box.min[axis] - from) / way, (box.max[axis] - from) / way];
      near = max(near, min(a, b));
      far = min(far, max(a, b));
    }
    if (near > far || far < 0) return null;
    return this.at(near >= 0 ? near : far, to);
  }
  intersectsBox(box) { return this.intersectBox(box, new Vector3()) !== null; }
  intersectTriangle(a, b, c, cullBack, to) {
    const { origin: o, direction: d } = this;
    const e1x = b.x - a.x, e1y = b.y - a.y, e1z = b.z - a.z;
    const e2x = c.x - a.x, e2y = c.y - a.y, e2z = c.z - a.z;
    const px = d.y * e2z - d.z * e2y, py = d.z * e2x - d.x * e2z, pz = d.x * e2y - d.y * e2x;
    const all = e1x * px + e1y * py + e1z * pz;
    if (cullBack ? all < 1e-12 : abs(all) < 1e-12) return null;
    const sx = o.x - a.x, sy = o.y - a.y, sz = o.z - a.z;
    const u = (sx * px + sy * py + sz * pz) / all;
    if (u < 0 || u > 1) return null;
    const qx = sy * e1z - sz * e1y, qy = sz * e1x - sx * e1z, qz = sx * e1y - sy * e1x;
    const v = (d.x * qx + d.y * qy + d.z * qz) / all;
    if (v < 0 || u + v > 1) return null;
    const t = (e2x * qx + e2y * qy + e2z * qz) / all;
    return t < 0 ? null : this.at(t, to);
  }
  applyMatrix4(m) {
    this.origin.applyMatrix4(m);
    this.direction.transformDirection(m);
    return this;
  }
}

export class Frustum {
  constructor(...planes) {
    this.planes = Array.from({ length: 6 }, (_, i) => planes[i] ?? new Plane());
  }
  setFromProjectionMatrix(m) {
    const e = m.elements;
    const row = (r) => [e[r], e[r + 4], e[r + 8], e[r + 12]];
    const last = row(3);
    [[0, -1], [0, 1], [1, 1], [1, -1], [2, -1], [2, 1]].forEach(([r, sign], i) => {
      this.planes[i].setComponents(...row(r).map((value, k) => last[k] + sign * value)).normalize();
    });
    return this;
  }
  copy(frustum) {
    this.planes.forEach((plane, i) => plane.copy(frustum.planes[i]));
    return this;
  }
  clone() { return new this.constructor().copy(this); }
  containsPoint(point) { return this.planes.every((plane) => plane.distanceToPoint(point) >= 0); }
  intersectsSphere(sphere) {
    return this.planes.every((plane) => plane.distanceToPoint(sphere.center) >= -sphere.radius);
  }
  intersectsBox(box) {
    return this.planes.every((plane) => {
      const { x, y, z } = plane.normal;
      const far = someVector.set(x > 0 ? box.max.x : box.min.x, y > 0 ? box.max.y : box.min.y, z > 0 ? box.max.z : box.min.z);
      return plane.distanceToPoint(far) >= 0;
    });
  }
  intersectsObject(object) {
    if (!object.geometry.boundingSphere) object.geometry.computeBoundingSphere();
    return this.intersectsSphere(object.geometry.boundingSphere.clone().applyMatrix4(object.matrixWorld));
  }
}

export class Spherical {
  constructor(radius = 1, phi = 0, theta = 0) {
    this.set(radius, phi, theta);
  }
  set(radius, phi, theta) {
    this.radius = radius;
    this.phi = phi;
    this.theta = theta;
    return this;
  }
  copy(s) { return this.set(s.radius, s.phi, s.theta); }
  clone() { return new this.constructor().copy(this); }
  makeSafe() {
    this.phi = clamp(this.phi, 0.000001, Math.PI - 0.000001);
    return this;
  }
  setFromVector3(v) { return this.setFromCartesianCoords(v.x, v.y, v.z); }
  setFromCartesianCoords(x, y, z) {
    const radius = sqrt(x * x + y * y + z * z);
    return radius === 0 ? this.set(0, 0, 0) : this.set(radius, acos(clamp(y / radius, -1, 1)), atan2(x, z));
  }
}

export class Cylindrical {
  constructor(radius = 1, theta = 0, y = 0) {
    this.set(radius, theta, y);
  }
  set(radius, theta, y) {
    this.radius = radius;
    this.theta = theta;
    this.y = y;
    return this;
  }
  copy(c) { return this.set(c.radius, c.theta, c.y); }
  clone() { return new this.constructor().copy(this); }
  setFromVector3(v) { return this.set(sqrt(v.x * v.x + v.z * v.z), atan2(v.x, v.z), v.y); }
}

// --------------------------------------------------------------------- colors

const toLinear = (c) => (c < 0.04045 ? c * 0.0773993808 : ((c + 0.055) / 1.055) ** 2.4);
const toScreen = (c) => (c < 0.0031308 ? c * 12.92 : 1.055 * c ** 0.41666 - 0.055);

// The names of colors that CSS has, each followed by its number.
const NAMES = {};
const named = (
  "aliceblue f0f8ff antiquewhite faebd7 aqua 00ffff aquamarine 7fffd4 azure f0ffff beige f5f5dc bisque ffe4c4 " +
  "black 000000 blanchedalmond ffebcd blue 0000ff blueviolet 8a2be2 brown a52a2a burlywood deb887 " +
  "cadetblue 5f9ea0 chartreuse 7fff00 chocolate d2691e coral ff7f50 cornflowerblue 6495ed cornsilk fff8dc " +
  "crimson dc143c cyan 00ffff darkblue 00008b darkcyan 008b8b darkgoldenrod b8860b darkgray a9a9a9 " +
  "darkgreen 006400 darkgrey a9a9a9 darkkhaki bdb76b darkmagenta 8b008b darkolivegreen 556b2f " +
  "darkorange ff8c00 darkorchid 9932cc darkred 8b0000 darksalmon e9967a darkseagreen 8fbc8f " +
  "darkslateblue 483d8b darkslategray 2f4f4f darkslategrey 2f4f4f darkturquoise 00ced1 darkviolet 9400d3 " +
  "deeppink ff1493 deepskyblue 00bfff dimgray 696969 dimgrey 696969 dodgerblue 1e90ff firebrick b22222 " +
  "floralwhite fffaf0 forestgreen 228b22 fuchsia ff00ff gainsboro dcdcdc ghostwhite f8f8ff gold ffd700 " +
  "goldenrod daa520 gray 808080 green 008000 greenyellow adff2f grey 808080 honeydew f0fff0 hotpink ff69b4 " +
  "indianred cd5c5c indigo 4b0082 ivory fffff0 khaki f0e68c lavender e6e6fa lavenderblush fff0f5 " +
  "lawngreen 7cfc00 lemonchiffon fffacd lightblue add8e6 lightcoral f08080 lightcyan e0ffff " +
  "lightgoldenrodyellow fafad2 lightgray d3d3d3 lightgreen 90ee90 lightgrey d3d3d3 lightpink ffb6c1 " +
  "lightsalmon ffa07a lightseagreen 20b2aa lightskyblue 87cefa lightslategray 778899 lightslategrey 778899 " +
  "lightsteelblue b0c4de lightyellow ffffe0 lime 00ff00 limegreen 32cd32 linen faf0e6 magenta ff00ff " +
  "maroon 800000 mediumaquamarine 66cdaa mediumblue 0000cd mediumorchid ba55d3 mediumpurple 9370db " +
  "mediumseagreen 3cb371 mediumslateblue 7b68ee mediumspringgreen 00fa9a mediumturquoise 48d1cc " +
  "mediumvioletred c71585 midnightblue 191970 mintcream f5fffa mistyrose ffe4e1 moccasin ffe4b5 " +
  "navajowhite ffdead navy 000080 oldlace fdf5e6 olive 808000 olivedrab 6b8e23 orange ffa500 orangered ff4500 " +
  "orchid da70d6 palegoldenrod eee8aa palegreen 98fb98 paleturquoise afeeee palevioletred db7093 " +
  "papayawhip ffefd5 peachpuff ffdab9 peru cd853f pink ffc0cb plum dda0dd powderblue b0e0e6 purple 800080 " +
  "rebeccapurple 663399 red ff0000 rosybrown bc8f8f royalblue 4169e1 saddlebrown 8b4513 salmon fa8072 " +
  "sandybrown f4a460 seagreen 2e8b57 seashell fff5ee sienna a0522d silver c0c0c0 skyblue 87ceeb " +
  "slateblue 6a5acd slategray 708090 slategrey 708090 snow fffafa springgreen 00ff7f steelblue 4682b4 " +
  "tan d2b48c teal 008080 thistle d8bfd8 tomato ff6347 turquoise 40e0d0 violet ee82ee wheat f5deb3 " +
  "white ffffff whitesmoke f5f5f5 yellow ffff00 yellowgreen 9acd32"
).split(" ");
for (let i = 0; i < named.length; i += 2) NAMES[named[i]] = parseInt(named[i + 1], 16);

export const SRGBColorSpace = "srgb";
export const LinearSRGBColorSpace = "srgb-linear";
export const NoColorSpace = "";
export const ColorManagement = { enabled: true, workingColorSpace: LinearSRGBColorSpace };

/** Kept as light, not as screens show it, like in three.js. */
export class Color {
  constructor(r = 1, g, b) {
    this.r = 1;
    this.g = 1;
    this.b = 1;
    this.set(r, g, b);
  }
  set(r, g, b) {
    if (g !== undefined && b !== undefined) return this.setRGB(r, g, b);
    if (r?.isColor) return this.copy(r);
    return typeof r === "number" ? this.setHex(r) : this.setStyle(String(r));
  }
  setScalar(s) { return this.setRGB(s, s, s); }
  setHex(hex, space = SRGBColorSpace) {
    hex = floor(hex);
    return this.setRGB(((hex >> 16) & 255) / 255, ((hex >> 8) & 255) / 255, (hex & 255) / 255, space);
  }
  setRGB(r, g, b, space = LinearSRGBColorSpace) {
    const screen = space === SRGBColorSpace;
    this.r = screen ? toLinear(r) : r;
    this.g = screen ? toLinear(g) : g;
    this.b = screen ? toLinear(b) : b;
    return this;
  }
  setHSL(h, s, l, space = LinearSRGBColorSpace) {
    h = MathUtils.euclideanModulo(h, 1);
    s = clamp(s, 0, 1);
    l = clamp(l, 0, 1);
    const part = (n) => {
      const k = (n + h * 12) % 12;
      return l - s * min(l, 1 - l) * max(-1, min(k - 3, 9 - k, 1));
    };
    return this.setRGB(part(0), part(8), part(4), space);
  }
  setStyle(style, space = SRGBColorSpace) {
    const text = style.trim().toLowerCase();
    const hex = /^#([0-9a-f]+)$/.exec(text)?.[1];
    if (hex?.length === 3) return this.setHex(parseInt([...hex].map((c) => c + c).join(""), 16), space);
    if (hex?.length === 6) return this.setHex(parseInt(hex, 16), space);
    const call = /^(rgb|hsl)a?\(([^)]*)\)$/.exec(text);
    if (call) {
      const parts = call[2].split(/[\s,/]+/).filter(Boolean);
      const [a, b, c] = parts.map((part) => (part.endsWith("%") ? parseFloat(part) / 100 : parseFloat(part)));
      if (call[1] === "hsl") return this.setHSL(a / 360, b, c, space);
      const whole = parts.map((part) => (part.endsWith("%") ? 1 : 255));
      return this.setRGB(min(1, a / whole[0]), min(1, b / whole[1]), min(1, c / whole[2]), space);
    }
    return this.setColorName(text, space);
  }
  setColorName(name, space = SRGBColorSpace) {
    const hex = NAMES[name.toLowerCase()];
    if (hex === undefined) console.warn(`there is no color named "${name}"`);
    return hex === undefined ? this : this.setHex(hex, space);
  }
  clone() { return new this.constructor().copy(this); }
  copy(c) {
    this.r = c.r;
    this.g = c.g;
    this.b = c.b;
    return this;
  }
  convertSRGBToLinear() { return this.setRGB(this.r, this.g, this.b, SRGBColorSpace); }
  convertLinearToSRGB() { return this.setRGB(toScreen(this.r), toScreen(this.g), toScreen(this.b)); }
  copySRGBToLinear(c) { return this.copy(c).convertSRGBToLinear(); }
  copyLinearToSRGB(c) { return this.copy(c).convertLinearToSRGB(); }
  getRGB(to, space = LinearSRGBColorSpace) {
    const turn = space === SRGBColorSpace ? toScreen : (c) => c;
    to.r = turn(this.r);
    to.g = turn(this.g);
    to.b = turn(this.b);
    return to;
  }
  getHex(space = SRGBColorSpace) {
    const { r, g, b } = this.getRGB({}, space);
    const byte = (c) => round(clamp(c * 255, 0, 255));
    return byte(r) * 65536 + byte(g) * 256 + byte(b);
  }
  getHexString(space) { return this.getHex(space).toString(16).padStart(6, "0"); }
  getHSL(to, space = LinearSRGBColorSpace) {
    const { r, g, b } = this.getRGB({}, space);
    const [high, low] = [max(r, g, b), min(r, g, b)];
    const [l, reach] = [(high + low) / 2, high - low];
    let [h, s] = [0, 0];
    if (reach > 0) {
      s = l <= 0.5 ? reach / (high + low) : reach / (2 - high - low);
      if (high === r) h = (g - b) / reach + (g < b ? 6 : 0);
      else if (high === g) h = (b - r) / reach + 2;
      else h = (r - g) / reach + 4;
      h /= 6;
    }
    to.h = h;
    to.s = s;
    to.l = l;
    return to;
  }
  getStyle(space = SRGBColorSpace) {
    const { r, g, b } = this.getRGB({}, space);
    return `rgb(${[r, g, b].map((c) => round(c * 255)).join()})`;
  }
  offsetHSL(h, s, l) {
    const now = this.getHSL({});
    return this.setHSL(now.h + h, now.s + s, now.l + l);
  }
  add(c) { return this.setRGB(this.r + c.r, this.g + c.g, this.b + c.b); }
  addColors(a, b) { return this.setRGB(a.r + b.r, a.g + b.g, a.b + b.b); }
  addScalar(s) { return this.setRGB(this.r + s, this.g + s, this.b + s); }
  sub(c) { return this.setRGB(max(0, this.r - c.r), max(0, this.g - c.g), max(0, this.b - c.b)); }
  multiply(c) { return this.setRGB(this.r * c.r, this.g * c.g, this.b * c.b); }
  multiplyScalar(s) { return this.setRGB(this.r * s, this.g * s, this.b * s); }
  lerp(c, t) { return this.lerpColors(this, c, t); }
  lerpColors(a, b, t) {
    return this.setRGB(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t);
  }
  lerpHSL(c, t) {
    const [a, b] = [this.getHSL({}), c.getHSL({})];
    const mix = (key) => MathUtils.lerp(a[key], b[key], t);
    return this.setHSL(mix("h"), mix("s"), mix("l"));
  }
  setFromVector3(v) { return this.setRGB(v.x, v.y, v.z); }
  applyMatrix3(m) { return this.setFromVector3(new Vector3(this.r, this.g, this.b).applyMatrix3(m)); }
  equals(c) { return c.r === this.r && c.g === this.g && c.b === this.b; }
  fromArray(a, o = 0) { return this.setRGB(a[o], a[o + 1], a[o + 2]); }
  toArray(a = [], o = 0) {
    [a[o], a[o + 1], a[o + 2]] = [this.r, this.g, this.b];
    return a;
  }
  fromBufferAttribute(a, i) { return this.setRGB(a.getX(i), a.getY(i), a.getZ(i)); }
  toJSON() { return this.getHex(); }
  *[Symbol.iterator]() { yield* [this.r, this.g, this.b]; }
}
Color.prototype.isColor = true;
Color.NAMES = NAMES;
