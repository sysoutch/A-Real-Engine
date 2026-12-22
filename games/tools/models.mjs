// Draws the models of Coin rush and of the knockdown demo: node games/tools/models.mjs
//
// Every model is made of triangles with a color per corner, so none needs a
// picture. Sizes are meters, Y is up. Models that look somewhere look along -Z,
// which is where `look_at` points them.

import { writeFileSync, mkdirSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const games = join(dirname(fileURLToPath(import.meta.url)), "..");
const folders = ["coin_rush", "coin_rush_csharp"].map((game) => join(games, game, "models"));
const knockdown = [join(games, "../crates/real_demos/models")];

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
    // Which way the shape faces, from two places right next to each one.
    const normal = (way) => {
      const across = unit(cross(way, Math.abs(way[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]));
      const step = (side) => sub(shape(unit(add(way, scale(side, 0.05)))), shape(unit(add(way, scale(side, -0.05)))));
      const found = unit(cross(step(across), step(cross(way, across))));
      return dot(found, way) < 0 ? scale(found, -1) : found;
    };
    for (const triangle of icosphere(detail)) {
      const places = triangle.map((way) => add(middle, scale(shape(way), radius)));
      this.triangle(places, triangle.map((way, index) => paint(way, places[index])), round ? triangle.map(normal) : undefined);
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

function write(name, parts, places = folders) {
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
        // Only for ground: its picture is seen from above and this many meters wide.
        ...(part.wide && {
          TEXCOORD_0: store(new Float32Array(unique.flatMap(({ place }) => [place[0] / part.wide + 0.5, place[2] / part.wide + 0.5])), count, "VEC2", 5126),
        }),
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
  for (const folder of places) writeFileSync(join(folder, `${name}.glb`), file);
  const triangles = parts.reduce((sum, part) => sum + part.corners.length / 3, 0);
  console.log(`${name}.glb: ${triangles} triangles, ${Math.ceil(file.length / 1024)} KB`);
}

// A square PNG. `pick(x, y)` gives red, green and blue from 0 to 255.
function writePicture(name, size, pick) {
  const rows = Buffer.alloc((size * 3 + 1) * size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) rows.set(pick(x, y).map(Math.round), y * (size * 3 + 1) + 1 + x * 3);
  }
  const chunk = (kind, data) => {
    const [head, tail, body] = [Buffer.alloc(4), Buffer.alloc(4), Buffer.concat([Buffer.from(kind), data])];
    head.writeUInt32BE(data.length);
    tail.writeUInt32BE(crc32(body) >>> 0);
    return Buffer.concat([head, body, tail]);
  };
  const about = Buffer.alloc(13);
  about.writeUInt32BE(size, 0);
  about.writeUInt32BE(size, 4);
  about.set([8, 2], 8);
  const file = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", about), chunk("IDAT", deflateSync(rows, { level: 9 })), chunk("IEND", Buffer.alloc(0)),
  ]);
  for (const folder of folders) {
    mkdirSync(join(folder, "../images"), { recursive: true });
    writeFileSync(join(folder, "../images", `${name}.png`), file);
  }
  console.log(`${name}.png: ${Math.ceil(file.length / 1024)} KB`);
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
    // Soft when stylized. The low-poly style makes flat sides of it.
    crown.ball([x, y, z], size, 2, {
      shape,
      round: true,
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
  const [part, ground, half] = [new Part("Beach", { rough: 0.95 }), new Part("Shore", { rough: 0.95 }), 10];
  // The picture brings the colors. This darkens the sand where it is wet.
  const tints = [["#ffffff", 0], ["#ffffff", 1.6], ["#d9cbb4", 2.4], ["#a69f86", 4.4], ["#7f8f86", 9]];
  const turn = (step) => (step / 160) * TAU;
  // The turf reaches further out in some places than in others.
  const uneven = (step) => 0.5 + 0.28 * Math.sin(turn(step) * 14) + 0.2 * Math.sin(turn(step) * 33 + 1) + 0.18 * Math.sin(turn(step) * 5 + 2);
  const tinted = (out) => {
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
      const colors = corners.map(([at]) => tinted(rows[at][0]));
      const normals = corners.map((corner) => normal(...corner));
      const up = cross(sub(places[1], places[0]), sub(places[2], places[0]))[1] > 0;
      const order = (list) => (up ? list : [...list].reverse());
      ground.quad(order(places), order(colors), order(normals));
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
  // And larger ones along the edge of the meadow, which would show as a line.
  for (let index = 0; index < 230; index++) {
    const at = (index + random(-0.4, 0.4)) * (steps / 230) + steps;
    const [step, share] = [Math.floor(at) % steps, at % 1];
    const edge = mix(place(0, step), place(0, step + 1), share);
    const root = add(edge, scale(sub(place(3, step), place(0, step)), random(-0.3, 0.35)));
    for (let blade = 0; blade < 4; blade++) {
      part.spike(add(root, [random(-0.16, 0.16), -0.05, random(-0.16, 0.16)]), unit([random(-0.7, 0.7), 1, random(-0.7, 0.7)]), 0.034, random(0.2, 0.44), dark, light, 3);
    }
  }
  write("beach", [part]);
  ground.wide = 32;
  write("shore", [ground]);

  // Where the turf ends, as a picture from above.
  const size = 320;
  const line = Array.from({ length: steps }, (_, step) => {
    const [from, to] = [place(0, step), place(3, step)];
    const share = (0.3 + uneven(step) * 1.1) / rows[3][0];
    return [from[0] + (to[0] - from[0]) * share, from[2] + (to[2] - from[2]) * share];
  });
  // Brown stands for a road, and the material says that it is one of sand.
  const [turf, sand] = [[73, 138, 51], [140, 96, 62]];
  writePicture("island", size, (x, y) => {
    const at = [x, y].map((value) => ((value + 0.5) / size - 0.5) * ground.wide);
    let [inside, near] = [false, Infinity];
    line.forEach((a, index) => {
      const b = line[(index + 1) % steps];
      if (a[1] > at[1] !== b[1] > at[1] && at[0] < a[0] + ((at[1] - a[1]) / (b[1] - a[1])) * (b[0] - a[0])) inside = !inside;
      const way = [b[0] - a[0], b[1] - a[1]];
      const along = clamp(((at[0] - a[0]) * way[0] + (at[1] - a[1]) * way[1]) / (way[0] ** 2 + way[1] ** 2 || 1));
      near = Math.min(near, Math.hypot(at[0] - a[0] - way[0] * along, at[1] - a[1] - way[1] * along));
    });
    const share = clamp(((inside ? near : -near) / 0.14) * 0.5 + 0.5);
    return sand.map((value, index) => value + (turf[index] - value) * share);
  });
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

// A crate: planks held by a frame. Its shades are gray enough for a material
// to tint it.
function crate(name, size, planks, seed) {
  const random = randomFrom(seed);
  const wood = new Part("Wood", { rough: 0.85 });
  const [light, frame, gap] = ["#e6c49a", "#c79a68", "#4a3220"].map(color);
  const [w, h, d] = size;
  const bar = Math.min(w, h, d) * 0.17;
  const inset = 0.022;
  wood.box([0, 0, 0], [w - inset * 2.6, h - inset * 2.6, d - inset * 2.6], gap, 0.004);
  // The planks lie along the longest side and make up all six faces.
  for (let index = 0; index < planks; index++) {
    const tint = () => scale(light, random(0.72, 1.06));
    const wide = (h - inset * 2) / planks;
    const y = -h / 2 + inset + wide * (index + 0.5);
    wood.box([0, y, 0], [w - inset * 2, wide - 0.012, d - inset * 2], tint(), 0.006);
  }
  for (const y of [-1, 1]) {
    const across = (d - inset * 2) / planks;
    for (let index = 0; index < planks; index++) {
      wood.box([0, (y * (h - inset * 2 - 0.02)) / 2, -d / 2 + inset + across * (index + 0.5)], [w - inset * 2 + 0.002, 0.024, across - 0.012], scale(light, random(0.72, 1.06)), 0.004);
    }
  }
  const beam = (middle, long) => wood.box(middle, long, scale(frame, random(0.88, 1.05)), 0.008);
  for (const a of [-1, 1]) for (const b of [-1, 1]) {
    beam([(a * (w - bar)) / 2, 0, (b * (d - bar)) / 2], [bar, h, bar]);
    beam([0, (a * (h - bar)) / 2, (b * (d - bar)) / 2], [w - bar * 2, bar, bar - 0.008]);
    beam([(a * (w - bar)) / 2, (b * (h - bar)) / 2, 0], [bar - 0.008, bar, d - bar * 2]);
  }
  // A nail in every corner of the front and back.
  const iron = color("#4c4a4d");
  for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) {
    wood.box([(x * (w - bar)) / 2, (y * (h - bar)) / 2, (z * (d + 0.002)) / 2], [bar * 0.3, bar * 0.3, 0.008], iron, 0.002);
  }
  write(name, [wood], knockdown);
}

// `top` and `bottom` are the numbers of dots on its two halves.
function domino(name, top, bottom) {
  const [w, h, d] = [0.55, 1, 0.12];
  const ivory = new Part("Ivory", { rough: 0.35 });
  const [white, ink] = ["#f3ead8", "#23262e"].map(color);
  ivory.box([0, 0, 0], [w, h, d], white, 0.022);
  const patterns = [[], [[0, 0]], [[-1, 1], [1, -1]], [[-1, 1], [0, 0], [1, -1]], [[-1, 1], [1, 1], [-1, -1], [1, -1]], [[-1, 1], [1, 1], [0, 0], [-1, -1], [1, -1]], [[-1, 1], [1, 1], [-1, 0], [1, 0], [-1, -1], [1, -1]]];
  for (const side of [-1, 1]) {
    ivory.box([0, 0, side * d / 2], [w * 0.74, 0.016, 0.004], ink, 0.001);
    const dots = [...patterns[top].map((dot) => [dot, 0.25]), ...patterns[bottom].map((dot) => [dot, -0.25])];
    for (const [[x, y], half] of dots) {
      const middle = [x * 0.135, half + y * 0.135, side * (d / 2 + 0.0015)];
      for (let index = 0; index < 14; index++) {
        const at = (step) => add(middle, [Math.cos((step / 14) * TAU) * 0.047, Math.sin((step / 14) * TAU) * 0.047 * side, 0]);
        ivory.triangle([middle, at(index), at(index + 1)], ink);
      }
    }
  }
  write(name, [ivory], knockdown);
}

// A steel barrel with two ribs, a yellow band and a bung in the lid.
function drum() {
  const steel = new Part("Steel", { metal: 0.1, rough: 0.42 });
  const [red, dark, yellow, black] = ["#d3281d", "#8e150f", "#ffc21f", "#1f1d20"].map(color);
  const [r, h] = [0.325, 0.5];
  const outline = [[0, -h, dark], [r, -h, dark], [r + 0.012, -h + 0.02, dark], [r + 0.012, -h + 0.04, dark], [r, -h + 0.055, red]];
  for (const y of [-0.17, 0.17]) outline.push([r, y - 0.03, red], [r + 0.014, y - 0.012, red], [r + 0.014, y + 0.012, red], [r, y + 0.03, red]);
  outline.push([r, h - 0.055, red], [r + 0.012, h - 0.04, dark], [r + 0.012, h - 0.02, dark], [r, h, dark], [r - 0.025, h, dark], [r - 0.03, h - 0.025, dark], [0, h - 0.025, red]);
  steel.lathe(outline, 28);
  // Slanted yellow and black stripes between the ribs.
  const sides = 56;
  for (let side = 0; side < sides; side++) {
    const at = (step, y) => {
      const angle = (step / sides) * TAU;
      return [Math.cos(angle) * (r + 0.004), y, -Math.sin(angle) * (r + 0.004)];
    };
    const tint = side % 8 < 4 ? yellow : black;
    steel.quad([at(side, -0.1), at(side + 1, -0.1), at(side + 5, 0.1), at(side + 4, 0.1)], tint);
  }
  steel.lathe([[0.045, h - 0.025, dark], [0.045, h - 0.005, dark], [0, h - 0.005, dark]], 8, { middle: [0.18, 0, 0] });
  write("drum", [steel], knockdown);
}

// A stone post with an iron basket for a fire. It stands on the ground.
function torch() {
  const random = randomFrom(5);
  const [stone, iron] = [new Part("Stone", { rough: 0.92 }), new Part("Iron", { metal: 0.6, rough: 0.5 })];
  const shades = ["#8d877c", "#a39c8e", "#7b766d"].map(color);
  stone.box([0, 0.09, 0], [0.72, 0.18, 0.72], shades[0], 0.03);
  stone.box([0, 0.24, 0], [0.58, 0.13, 0.58], shades[1], 0.03);
  for (let row = 0; row < 5; row++) {
    stone.box([0, 0.42 + row * 0.24, 0], [0.42 + random(-0.015, 0.015), 0.23, 0.42 + random(-0.015, 0.015)], shades[row % 3], 0.025, random(-0.05, 0.05));
  }
  stone.box([0, 1.56, 0], [0.56, 0.1, 0.56], shades[1], 0.025);
  const [black, rust] = ["#26262b", "#4b4346"].map(color);
  iron.lathe([[0.1, 1.6, black], [0.2, 1.66, black], [0.27, 1.8, rust], [0.25, 1.8, rust], [0.17, 1.7, black], [0, 1.68, black]], 14);
  for (let index = 0; index < 7; index++) {
    const angle = (index / 7) * TAU;
    iron.spike([Math.cos(angle) * 0.26, 1.78, Math.sin(angle) * 0.26], unit([Math.cos(angle) * 0.25, 1, Math.sin(angle) * 0.25]), 0.025, 0.17, black, rust, 5);
  }
  for (let index = 0; index < 5; index++) {
    const angle = index * 1.3;
    iron.box([Math.cos(angle) * 0.07, 1.78, Math.sin(angle) * 0.07], [0.3, 0.07, 0.07], color("#3a2416"), 0.012, angle);
  }
  write("torch", [stone, iron], knockdown);
}

// One length of a low wall along X, four meters long.
function wall() {
  const random = randomFrom(31);
  const stone = new Part("Stone", { rough: 0.92 });
  const shades = ["#98907f", "#aaa18f", "#857e71", "#8f9478"].map(color);
  stone.box([0, 0.26, 0], [3.96, 0.5, 0.34], color("#4d483f"), 0.01);
  for (let row = 0; row < 3; row++) {
    let x = -2;
    while (x < 1.99) {
      let long = Math.min(random(0.4, 0.75), 2 - x);
      if (2 - x - long < 0.25) long = 2 - x;
      stone.box([x + long / 2, 0.1 + row * 0.2, random(-0.012, 0.012)], [long - 0.02, 0.185, 0.42], scale(shades[Math.floor(random(0, 4))], random(0.88, 1.08)), 0.025);
      x += long;
    }
  }
  for (let index = 0; index < 5; index++) {
    stone.box([-1.6 + index * 0.8, 0.67, 0], [0.785, 0.13, 0.54], scale(shades[1], random(0.95, 1.12)), 0.03);
  }
  write("wall", [stone], knockdown);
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
crate("crate", [0.7, 0.7, 0.7], 4, 3);
crate("chest", [0.8, 0.4, 0.4], 3, 8);
domino("domino_1", 6, 1);
domino("domino_2", 3, 4);
domino("domino_3", 5, 2);
drum();
torch();
wall();
