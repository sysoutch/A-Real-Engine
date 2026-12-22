// Draws the models of Coin rush: node games/tools/models.mjs
//
// Every model is made of triangles with a color per corner, so none needs a
// picture. Sizes are meters, Y is up. Models that look somewhere look along -Z,
// which is where `look_at` points them.

import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const games = join(dirname(fileURLToPath(import.meta.url)), "..");
const folders = ["coin_rush", "coin_rush_csharp"].map((game) => join(games, game, "models"));

// ------------------------------------------------------------------ numbers

const add = (a, b) => a.map((value, index) => value + b[index]);
const sub = (a, b) => a.map((value, index) => value - b[index]);
const scale = (a, by) => a.map((value) => value * by);
const dot = (a, b) => a.reduce((sum, value, index) => sum + value * b[index], 0);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a) => scale(a, 1 / (Math.hypot(...a) || 1));
const mix = (a, b, t) => a.map((value, index) => value + (b[index] - value) * t);
const clamp = (value) => Math.min(Math.max(value, 0), 1);
const smooth = (from, to, value) => {
  const t = clamp((value - from) / (to - from));
  return t * t * (3 - 2 * t);
};
const TAU = Math.PI * 2;

// The same numbers on every computer, so that a second run changes nothing.
function randomFrom(seed) {
  let state = seed;
  return (low = 0, high = 1) => {
    state = (state + 0x6d2b79f5) | 0;
    let bits = Math.imul(state ^ (state >>> 15), 1 | state);
    bits = (bits + Math.imul(bits ^ (bits >>> 7), 61 | bits)) ^ bits;
    return low + (((bits ^ (bits >>> 14)) >>> 0) / 4294967296) * (high - low);
  };
}

// "#rrggbb" to linear light, as glTF wants it.
const color = (hex) =>
  [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });

// ------------------------------------------------------------------- shapes

// Collects triangles for one material.
class Part {
  constructor(name, { metal = 0, rough = 0.85, glow = [0, 0, 0] } = {}) {
    Object.assign(this, { name, metal, rough, glow, corners: [] });
  }

  // `normals` make it look round. Without them the triangle looks flat.
  triangle(places, colors, normals) {
    const flat = unit(cross(sub(places[1], places[0]), sub(places[2], places[0])));
    if (!Number.isFinite(flat[0]) || Math.hypot(...flat) < 0.5) return;
    const each = Array.isArray(colors[0]) ? colors : [colors, colors, colors];
    places.forEach((place, index) => {
      this.corners.push({ place, normal: normals?.[index] ?? flat, color: each[index] });
    });
  }

  quad([a, b, c, d], colors, normals) {
    const pick = (list, indices) => (Array.isArray(list?.[0]) ? indices.map((index) => list[index]) : list);
    this.triangle([a, b, c], pick(colors, [0, 1, 2]), pick(normals, [0, 1, 2]));
    this.triangle([a, c, d], pick(colors, [0, 2, 3]), pick(normals, [0, 2, 3]));
  }

  // A box with slanted edges.
  box(middle, size, tint, edge = 0.04, turn = 0) {
    const half = scale(size, 0.5);
    const cut = Math.min(edge, ...half.map((side) => side * 0.45));
    const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
    const at = (place) => add(middle, [place[0] * cos + place[2] * sin, place[1], place[2] * cos - place[0] * sin]);
    const signs = [-1, 1];
    // A corner, pulled in on all axes but one.
    const corner = (sign, axis) => at(sign.map((side, index) => side * (half[index] - (index === axis ? 0 : cut))));
    const face = (places, out) => {
      const normal = cross(sub(places[1], places[0]), sub(places[2], places[0]));
      const turned = sub(at(out), middle);
      this.quad(dot(normal, turned) > 0 ? places : [...places].reverse(), tint);
    };
    for (const axis of [0, 1, 2]) {
      const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
      const make = (a, b, c) => {
        const sign = [0, 0, 0];
        [sign[axis], sign[u], sign[v]] = [a, b, c];
        return sign;
      };
      for (const side of signs) {
        face([[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([b, c]) => corner(make(side, b, c), axis)), make(side, 0, 0));
        for (const other of signs) {
          // The slanted edge between this side and the next axis' side.
          face(
            [
              corner(make(side, other, -1), axis),
              corner(make(side, other, 1), axis),
              corner(make(side, other, 1), u),
              corner(make(side, other, -1), u),
            ],
            make(side, other, 0),
          );
        }
      }
    }
    for (const x of signs) for (const y of signs) for (const z of signs) {
      const places = [0, 1, 2].map((axis) => corner([x, y, z], axis));
      this.triangle(x * y * z > 0 ? places : places.reverse(), tint);
    }
  }

  // Turns an outline of [radius, height, color] around the Y axis, bottom to top.
  lathe(outline, sides, { middle = [0, 0, 0], round = false, wobble = () => 1 } = {}) {
    const place = ([radius, height], side) => {
      const angle = (side / sides) * TAU;
      const reach = radius * wobble(side % sides, height);
      return add(middle, [Math.cos(angle) * reach, height, -Math.sin(angle) * reach]);
    };
    for (let row = 0; row + 1 < outline.length; row++) {
      const [low, high] = [outline[row], outline[row + 1]];
      const slope = unit([high[1] - low[1], low[0] - high[0]]);
      for (let side = 0; side < sides; side++) {
        const normal = (at) => {
          const angle = (at / sides) * TAU;
          return unit([Math.cos(angle) * slope[0], slope[1], -Math.sin(angle) * slope[0]]);
        };
        this.quad(
          [place(low, side), place(low, side + 1), place(high, side + 1), place(high, side)],
          [low[2], low[2], high[2], high[2]],
          round ? [normal(side), normal(side + 1), normal(side + 1), normal(side)] : undefined,
        );
      }
    }
  }

  // A ball of even triangles. `shape` moves its corners, `paint` colors them.
  ball(middle, radius, detail, { shape = (way) => way, paint, round = false }) {
    for (const triangle of icosphere(detail)) {
      const places = triangle.map((way) => add(middle, scale(shape(way), radius)));
      this.triangle(places, triangle.map((way, index) => paint(way, places[index])), round ? triangle : undefined);
    }
  }

  // A cone from `root` along `way`.
  spike(root, way, width, length, low, high, sides = 7) {
    const across = unit(cross(way, Math.abs(way[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]));
    const along = cross(way, across);
    const rim = (side) => {
      const angle = (side / sides) * TAU;
      return add(root, add(scale(across, Math.cos(angle) * width), scale(along, Math.sin(angle) * width)));
    };
    const tip = add(root, scale(way, length));
    for (let side = 0; side < sides; side++) {
      this.triangle([rim(side), rim(side + 1), tip], [low, low, high]);
    }
  }
}

function icosphere(detail) {
  const t = (1 + Math.sqrt(5)) / 2;
  const points = [
    [-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t],
    [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1],
  ].map(unit);
  let triangles = [
    [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
    [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
  ].map((triangle) => triangle.map((index) => points[index]));
  for (let step = 0; step < detail; step++) {
    triangles = triangles.flatMap(([a, b, c]) => {
      const [ab, bc, ca] = [unit(add(a, b)), unit(add(b, c)), unit(add(c, a))];
      return [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]];
    });
  }
  return triangles;
}

// ------------------------------------------------------------------ writing

function write(name, parts) {
  const chunks = [];
  const [views, accessors] = [[], []];
  let length = 0;
  const store = (data, count, type, componentType, more = {}) => {
    const bytes = Buffer.from(data.buffer);
    chunks.push(bytes, Buffer.alloc((4 - (bytes.length % 4)) % 4));
    views.push({ buffer: 0, byteOffset: length, byteLength: bytes.length });
    accessors.push({ bufferView: views.length - 1, componentType, count, type, ...more });
    length += bytes.length + ((4 - (bytes.length % 4)) % 4);
    return accessors.length - 1;
  };
  const primitives = parts.map((part, material) => {
    // Corners that are the same are only stored once.
    const [known, unique, indices] = [new Map(), [], []];
    for (const corner of part.corners) {
      const key = [...corner.place, ...corner.normal, ...corner.color].map((value) => value.toFixed(4)).join();
      if (!known.has(key)) {
        known.set(key, unique.length);
        unique.push(corner);
      }
      indices.push(known.get(key));
    }
    const count = unique.length;
    const each = (axis, pick) => unique.reduce((found, corner) => pick(found, Math.fround(corner.place[axis])), pick === Math.min ? Infinity : -Infinity);
    const bytes = unique.flatMap((corner) => [...corner.color.map((value) => Math.round(clamp(value) * 65535)), 65535]);
    return {
      material,
      attributes: {
        POSITION: store(new Float32Array(unique.flatMap((corner) => corner.place)), count, "VEC3", 5126, {
          min: [0, 1, 2].map((axis) => each(axis, Math.min)),
          max: [0, 1, 2].map((axis) => each(axis, Math.max)),
        }),
        NORMAL: store(new Float32Array(unique.flatMap((corner) => corner.normal)), count, "VEC3", 5126),
        COLOR_0: store(new Uint16Array(bytes), count, "VEC4", 5123, { normalized: true }),
      },
      indices: count > 65535 ? store(new Uint32Array(indices), indices.length, "SCALAR", 5125) : store(new Uint16Array(indices), indices.length, "SCALAR", 5123),
    };
  });
  const json = {
    asset: { version: "2.0", generator: "games/tools/models.mjs" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ name, mesh: 0 }],
    meshes: [{ name, primitives }],
    materials: parts.map((part) => ({
      name: part.name,
      pbrMetallicRoughness: { metallicFactor: part.metal, roughnessFactor: part.rough },
      emissiveFactor: part.glow,
    })),
    buffers: [{ byteLength: length }],
    bufferViews: views,
    accessors,
  };
  const text = Buffer.from(JSON.stringify(json));
  const head = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, " ")]);
  const body = Buffer.concat(chunks);
  const word = (...values) => Buffer.from(new Uint32Array(values).buffer);
  const file = Buffer.concat([
    word(0x46546c67, 2, 28 + head.length + body.length),
    word(head.length, 0x4e4f534a), head,
    word(body.length, 0x004e4942), body,
  ]);
  for (const folder of folders) writeFileSync(join(folder, `${name}.glb`), file);
  const triangles = parts.reduce((sum, part) => sum + part.corners.length / 3, 0);
  console.log(`${name}.glb: ${triangles} triangles, ${Math.ceil(file.length / 1024)} KB`);
}

// ------------------------------------------------------------------- models

// A thick coin that stands upright, with a raised rim and a star on both sides.
function coin() {
  const gold = new Part("Gold", { metal: 0.35, rough: 0.3, glow: [0.2, 0.085, 0.002] });
  const [bright, middle, deep] = ["#ffcf3f", "#ffab12", "#c96502"].map(color);
  const [radius, rim, half] = [0.44, 0.35, 0.065];
  const sides = 40;
  const at = (reach, angle, z) => [Math.cos(angle) * reach, Math.sin(angle) * reach, z];
  for (let side = 0; side < sides; side++) {
    const [a, b] = [side, side + 1].map((index) => (index / sides) * TAU);
    const out = (angle) => [Math.cos(angle), Math.sin(angle), 0];
    // Around the outside, with a notch in every other piece.
    const reach = side % 2 ? radius : radius - 0.008;
    gold.quad([at(reach, a, -half * 0.8), at(reach, b, -half * 0.8), at(reach, b, half * 0.8), at(reach, a, half * 0.8)], side % 2 ? middle : deep, [out(a), out(b), out(b), out(a)]);
    for (const face of [-1, 1]) {
      const ring = (r1, z1, r2, z2, tint) => {
        const places = [at(r1, a, z1 * face), at(r1, b, z1 * face), at(r2, b, z2 * face), at(r2, a, z2 * face)];
        gold.quad(face > 0 ? places : places.reverse(), tint);
      };
      ring(radius, half * 0.8, radius - 0.02, half, bright);
      ring(radius - 0.02, half, rim + 0.012, half, bright);
      ring(rim + 0.012, half, rim, half * 0.45, deep);
      ring(rim, half * 0.45, 0, half * 0.45, middle);
    }
  }
  // The star rises to a ridge in the middle.
  for (const face of [-1, 1]) {
    const point = (index) => at(index % 2 ? 0.115 : 0.27, (index / 10) * TAU + Math.PI / 2, half * 0.45 * face);
    const top = [0, 0, half * 1.35 * face];
    for (let index = 0; index < 10; index++) {
      const places = [point(index), point(index + 1), top];
      gold.triangle(face > 0 ? places : places.reverse(), index % 2 ? bright : mix(bright, middle, 0.6));
    }
  }
  write("coin", [gold]);
}

// Old masonry with turf on top. `width` is also its depth.
function block(name, width, height, seed) {
  const random = randomFrom(seed);
  const [stone, turf] = [new Part("Stone", { rough: 0.9 }), new Part("Turf", { rough: 0.95 })];
  const stones = ["#b3a78f", "#a39a86", "#c2b69c", "#978d7c", "#aaa28f"].map(color);
  const moss = color("#6f8a45");
  const [cap, deep] = [0.2, 0.34];
  const wall = height - cap * 0.6;
  stone.box([0, wall / 2, 0], [width - 0.2, wall, width - 0.2], color("#4a443c"), 0.01);
  const rows = Math.round(wall / 0.42);
  for (let row = 0; row < rows; row++) {
    const tall = wall / rows;
    const y = (row + 0.5) * tall;
    for (let side = 0; side < 4; side++) {
      const angle = (side * TAU) / 4;
      // Rows take turns at the corners, as real walls do.
      const first = (row + side) % 2 === 0;
      const [from, to] = [-width / 2 + (first ? 0 : deep), width / 2 - (first ? deep : 0)];
      let x = from;
      while (x < to - 0.01) {
        let long = random(0.5, 0.95);
        if (to - x - long < 0.35) long = to - x;
        const out = width / 2 - deep / 2 + random(-0.035, 0.02);
        const middle = x + long / 2;
        const place = [middle * Math.cos(angle) + out * Math.sin(angle), y, out * Math.cos(angle) - middle * Math.sin(angle)];
        const old = random() < 0.22 || (row === 0 && random() < 0.4) ? random(0.35, 0.8) : 0;
        const tint = scale(mix(stones[Math.floor(random(0, stones.length))], moss, old), random(0.88, 1.08));
        stone.box(place, [long - 0.025, tall - 0.025, deep], tint, 0.045, angle);
        x += long;
      }
    }
  }
  // Turf that hangs over the edge in blades.
  const [light, dark] = ["#4c9a2f", "#286724"].map(color);
  const over = width / 2 + 0.07;
  const soft = 0.09;
  const ring = (reach, y) => {
    const places = [];
    for (let side = 0; side < 4; side++) {
      const angle = (side * TAU) / 4;
      for (let step = 0; step < 12; step++) {
        const x = (step / 12) * 2 - 1;
        places.push([(x * Math.cos(angle) + Math.sin(angle)) * reach, y, (Math.cos(angle) - x * Math.sin(angle)) * reach]);
      }
    }
    return places;
  };
  const rings = [ring(over, height - cap), ring(over, height - soft), ring(over - soft, height)];
  for (let index = 0; index < 48; index++) {
    const next = (index + 1) % 48;
    turf.quad([rings[0][index], rings[0][next], rings[1][next], rings[1][index]], [dark, dark, light, light]);
    turf.quad([rings[1][index], rings[1][next], rings[2][next], rings[2][index]], light);
    turf.triangle([rings[2][index], rings[2][next], [0, height, 0]], [light, light, mix(light, dark, 0.25)]);
    const drop = random(0.08, 0.3);
    const tip = scale(add(rings[0][index], rings[0][next]), 0.5);
    turf.triangle([rings[0][next], rings[0][index], [tip[0], tip[1] - drop, tip[2]]], [dark, dark, scale(dark, 0.8)]);
    turf.triangle([rings[0][index], [tip[0] * 0.985, tip[1] - drop, tip[2] * 0.985], rings[0][next]], scale(dark, 0.6));
  }
  // Tufts, and a few flowers.
  for (let index = 0; index < 90; index++) {
    const root = [random(-1, 1) * (width / 2 - 0.12), height, random(-1, 1) * (width / 2 - 0.12)];
    for (let blade = 0; blade < 3; blade++) {
      turf.spike(root, unit([random(-0.5, 0.5), 1, random(-0.5, 0.5)]), 0.022, random(0.12, 0.26), dark, light, 3);
    }
  }
  const petals = ["#ffffff", "#ffd84a", "#ff8fb0"].map(color);
  for (let index = 0; index < 9; index++) {
    const root = [random(-1, 1) * (width / 2 - 0.2), height, random(-1, 1) * (width / 2 - 0.2)];
    const tall = random(0.16, 0.26);
    turf.spike(root, [0, 1, 0], 0.012, tall, dark, light, 3);
    const tint = petals[index % petals.length];
    turf.ball(add(root, [0, tall, 0]), 0.045, 0, { shape: ([x, y, z]) => [x, y * 0.5, z], paint: () => tint });
  }
  write(name, [stone, turf]);
}

// What hunts the player: a ball of spikes that rolls, and a face that does not.
function chaser() {
  const skin = new Part("Skin", { rough: 0.32, glow: [0.035, 0, 0] });
  const [red, dark] = ["#e0261c", "#7d0b12"].map(color);
  skin.ball([0, 0, 0], 0.4, 3, { round: true, paint: ([, y]) => mix(red, dark, clamp(0.35 - y * 0.35)) });
  const horn = new Part("Horn", { rough: 0.5 });
  const [root, tip] = ["#5c1a14", "#ffe3b0"].map(color);
  const spikes = 34;
  for (let index = 0; index < spikes; index++) {
    // Evenly spread over the ball.
    const y = 1 - ((index + 0.5) / spikes) * 2;
    const flat = Math.sqrt(1 - y * y);
    const angle = index * 2.39996;
    const way = [Math.cos(angle) * flat, y, Math.sin(angle) * flat];
    horn.spike(scale(way, 0.375), way, 0.072, 0.17, root, tip, 6);
  }
  write("chaser", [skin, horn]);

  const eye = new Part("Eye", { rough: 0.15 });
  const [white, black, brow] = ["#fffaf0", "#140a0a", "#4d070c"].map(color);
  for (const side of [-1, 1]) {
    const middle = [side * 0.155, 0.15, -0.4];
    eye.ball(middle, 0.15, 2, { round: true, paint: () => white });
    // The pupils look inwards and ahead.
    eye.ball(add(middle, [side * -0.03, -0.012, -0.095]), 0.075, 2, { round: true, paint: () => black });
    eye.ball(add(middle, [side * -0.052, 0.022, -0.158]), 0.018, 1, { round: true, paint: () => white });
    const [inner, outer] = [[side * 0.03, 0.225, -0.56], [side * 0.31, 0.375, -0.46]];
    const thick = [0, 0.085, 0.02];
    const back = [0, 0.03, 0.14];
    const [a, b, c, d] = [inner, outer, add(outer, thick), add(inner, thick)];
    const bar = [[a, b, c, d], [d, c, add(c, back), add(d, back)], [b, a, add(a, back), add(b, back)], [b, add(b, back), add(c, back), c], [add(a, back), a, d, add(d, back)]];
    for (const places of bar) eye.quad(side < 0 ? places : [...places].reverse(), brow);
  }
  write("chaser_face", [eye]);
}

// A round leafy tree of a few lumps.
function tree(name, seed, leaves) {
  const random = randomFrom(seed);
  const [bark, crown] = [new Part("Bark", { rough: 0.95 }), new Part("Leaves", { rough: 0.9 })];
  const [low, high] = ["#5a3a22", "#8a5f3a"].map(color);
  const lean = [random(-0.12, 0.12), random(-0.12, 0.12)];
  bark.lathe([[0.27, 0, low], [0.17, 0.22, low], [0.13, 0.7, high], [0.12, 1.4, high]], 9, { wobble: (side) => 0.86 + 0.28 * ((side * 7) % 5) / 5 });
  bark.spike([0.03, 0.85, 0], unit([0.8, 0.75, 0.2]), 0.065, 0.75, high, high, 6);
  bark.spike([-0.03, 0.95, 0], unit([-0.75, 0.8, -0.25]), 0.06, 0.7, high, high, 6);
  const [deep, middle, light] = leaves.map(color);
  const lumps = [[0, 1.95, 0, 0.78], [0.55, 1.62, 0.18, 0.52], [-0.52, 1.7, -0.2, 0.55], [0.08, 1.58, 0.55, 0.5], [-0.12, 1.62, -0.56, 0.5], [0.2 + lean[0], 2.45, 0.05 + lean[1], 0.5]];
  for (const [x, y, z, size] of lumps) {
    const bumps = Array.from({ length: 9 }, () => ({ way: unit([random(-1, 1), random(-1, 1), random(-1, 1)]), high: random(0.05, 0.2) }));
    const shape = (way) => scale(way, 0.88 + bumps.reduce((sum, bump) => sum + bump.high * smooth(0.55, 1, dot(way, bump.way)), 0));
    crown.ball([x, y, z], size, 2, {
      shape,
      paint: (way, place) => {
        // Darker underneath and inside, bright on top.
        const up = clamp((place[1] - 1.1) / 1.7) * 0.6 + clamp(way[1] * 0.5 + 0.5) * 0.4;
        return up < 0.5 ? mix(deep, middle, up * 2) : mix(middle, light, up * 2 - 1);
      },
    });
  }
  write(name, [bark, crown]);
}

function rock() {
  const random = randomFrom(77);
  const part = new Part("Rock", { rough: 0.9 });
  const [low, high] = ["#6b6660", "#beb6a8"].map(color);
  const cuts = Array.from({ length: 14 }, () => ({ way: unit([random(-1, 1), random(-0.5, 1), random(-1, 1)]), at: random(0.62, 0.92) }));
  // Every cut takes a flat slice off the ball.
  const shape = (way) => scale(way, cuts.reduce((reach, cut) => Math.min(reach, dot(way, cut.way) > 0.05 ? cut.at / dot(way, cut.way) : reach), 1));
  part.ball([0, 0.18, 0], 0.62, 3, {
    shape: (way) => shape(way).map((value, axis) => value * [1.15, 0.8, 0.95][axis]),
    paint: ([, y]) => mix(low, high, clamp(y * 0.6 + 0.5)),
  });
  write("rock", [part]);
}

// The shore around the square meadow: turf, dry sand, wet sand, lake bed.
function beach() {
  const [part, half] = [new Part("Beach", { rough: 0.95 }), 10];
  const tints = [["#3f7d2c", 0], ["#8f9a4a", 0.35], ["#e9cf92", 0.8], ["#e2c384", 1.9], ["#b08f5c", 2.7], ["#7d7350", 4.4], ["#5d6a58", 9]];
  // The turf reaches further out in some places than in others.
  const uneven = (step) => 0.5 + 0.28 * Math.sin(step * 0.55) + 0.2 * Math.sin(step * 1.31 + 1) + 0.18 * Math.sin(step * 0.21 + 2);
  const tinted = (reach, step) => {
    const out = reach < 2 ? Math.max(reach - uneven(step) * 1.1, reach && 0.01) : reach;
    const next = tints.findIndex(([, at]) => at > out);
    if (next < 1) return color(tints[next < 0 ? tints.length - 1 : 0][0]);
    const [[from, start], [to, end]] = [tints[next - 1], tints[next]];
    return mix(color(from), color(to), (out - start) / (end - start));
  };
  // How far out each row is, and how deep. The lake's surface is at -0.7.
  const rows = [[0, 0], [0.3, -0.03], [0.6, -0.08], [0.95, -0.16], [1.5, -0.3], [2.3, -0.6], [3.2, -1.05], [4.6, -1.75], [6.6, -2.6]];
  const steps = 160;
  const waves = (angle) => 1 + 0.2 * Math.sin(angle * 3 + 0.6) + 0.14 * Math.sin(angle * 5 + 2.1) + 0.07 * Math.sin(angle * 11 + 4);
  const place = (row, step) => {
    const along = (((step % steps) / steps) * 4 + 4) % 4;
    const side = Math.floor(along);
    const x = (along - side) * 2 - 1;
    const angle = (side * TAU) / 4;
    const edge = [x * Math.cos(angle) + Math.sin(angle), Math.cos(angle) - x * Math.sin(angle)].map((value) => value * half);
    // Outwards from the edge, and evenly around the corners.
    const round = Math.max(Math.abs(x) - 0.6, 0) / 0.4;
    const out = unit([edge[0] / half - (Math.abs(edge[0]) < half - 1e-6 ? Math.sign(edge[0]) * (Math.abs(edge[0]) / half) * (1 - round * 0.5 - 0.5 * round ** 3) : 0), edge[1] / half - (Math.abs(edge[1]) < half - 1e-6 ? Math.sign(edge[1]) * (Math.abs(edge[1]) / half) * (1 - round * 0.5 - 0.5 * round ** 3) : 0)]);
    const reach = rows[row][0] * waves(((step % steps) / steps) * TAU);
    return [edge[0] + out[0] * reach, rows[row][1], edge[1] + out[1] * reach];
  };
  const normal = (row, step) => {
    const [up, down] = [place(Math.max(row - 1, 0), step), place(Math.min(row + 1, rows.length - 1), step)];
    const [left, right] = [place(row, step + steps - 1), place(row, step + 1)];
    const found = unit(cross(sub(right, left), sub(up, down)));
    return found[1] < 0 ? scale(found, -1) : found;
  };
  for (let row = 0; row + 1 < rows.length; row++) {
    for (let step = 0; step < steps; step++) {
      const corners = [[row, step], [row + 1, step], [row + 1, step + 1], [row, step + 1]];
      const places = corners.map((corner) => place(...corner));
      const colors = corners.map(([at, step]) => tinted(rows[at][0], step % steps));
      const normals = corners.map((corner) => normal(...corner));
      const up = cross(sub(places[1], places[0]), sub(places[2], places[0]))[1] > 0;
      const order = (list) => (up ? list : [...list].reverse());
      part.quad(order(places), order(colors), order(normals));
    }
  }
  // Loose tufts where the turf ends.
  const random = randomFrom(31);
  const [dark, light] = ["#2c6b25", "#69b53a"].map(color);
  for (let index = 0; index < 150; index++) {
    const step = Math.floor(random(0, steps));
    const [from, to] = [place(0, step), place(3, step)];
    const root = mix(from, to, clamp(random(0, 1) * (0.25 + uneven(step))));
    for (let blade = 0; blade < 4; blade++) {
      part.spike(add(root, [random(-0.09, 0.09), -0.03, random(-0.09, 0.09)]), unit([random(-0.6, 0.6), 1, random(-0.6, 0.6)]), 0.022, random(0.14, 0.34), dark, light, 3);
    }
  }
  write("beach", [part]);
}

// Planks on posts, from the shore out over the water along +X.
function jetty() {
  const random = randomFrom(5);
  const wood = new Part("Wood", { rough: 0.9 });
  const planks = ["#a87b4d", "#96693f", "#b98a5b", "#8b6340"].map(color);
  const post = color("#5e432b");
  const long = 6;
  for (let x = 0.2; x < long; x += 0.36) {
    wood.box([x, -0.05 + random(-0.012, 0.012), random(-0.05, 0.05)], [0.32, 0.08, 1.7], scale(planks[Math.floor(random(0, 4))], random(0.85, 1.1)), 0.015, random(-0.025, 0.025));
  }
  for (const z of [-0.6, 0.6]) wood.box([long / 2, -0.17, z], [long, 0.16, 0.14], post, 0.02);
  for (const x of [1.6, 3.6, 5.7]) {
    for (const z of [-0.86, 0.86]) {
      const top = 0.28 + random(-0.05, 0.08);
      wood.lathe([[0.1, -2.6, post], [0.1, top, post], [0.085, top + 0.03, planks[2]], [0, top + 0.03, planks[2]]], 8, { middle: [x, 0, z] });
    }
  }
  write("jetty", [wood]);
}

coin();
block("block_low", 3, 1.5, 11);
block("block_high", 3, 2.5, 23);
chaser();
tree("tree", 4, ["#1f5c2a", "#3f9a34", "#a6d850"]);
tree("tree_gold", 9, ["#7a5a1c", "#c99a2a", "#ffe071"]);
rock();
beach();
jetty();
