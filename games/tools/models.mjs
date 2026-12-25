// Draws the ground of Coin rush's levels, what stands in the sea there, and the
// wall of the knockdown demo: node games/tools/models.mjs. Everything else is
// made from a few numbers by the example `game_models` of the crate `real_props`.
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
// The C# version has the first level only.
const levels = [folders[0]];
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
function writePicture(name, size, pick, places = folders) {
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
  for (const folder of places) {
    mkdirSync(join(folder, "../images"), { recursive: true });
    writeFileSync(join(folder, "../images", `${name}.png`), file);
  }
  console.log(`${name}.png: ${Math.ceil(file.length / 1024)} KB`);
}

// ------------------------------------------------------------------- models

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

// Whether a place seen from above is inside an outline, and how far it is from
// its line: positive inside, negative outside.
function depthInside(line, at) {
  let [inside, near] = [false, Infinity];
  line.forEach((a, index) => {
    const b = line[(index + 1) % line.length];
    if (a[1] > at[1] !== b[1] > at[1] && at[0] < a[0] + ((at[1] - a[1]) / (b[1] - a[1])) * (b[0] - a[0])) inside = !inside;
    const way = [b[0] - a[0], b[1] - a[1]];
    const along = clamp(((at[0] - a[0]) * way[0] + (at[1] - a[1]) * way[1]) / (way[0] ** 2 + way[1] ** 2 || 1));
    near = Math.min(near, Math.hypot(at[0] - a[0] - way[0] * along, at[1] - a[1] - way[1] * along));
  });
  return inside ? near : -near;
}

// Flat islands with a slope into the sea, all in one model. Each has a middle, half
// its width and depth, and a number that says how square it is: 2 is an
// ellipse, more has corners. `shore` lists how far out each row of the slope
// is, how deep, and its tint. With `turf`, a picture from above says where
// grass ends and sand begins.
function islands(name, list, { shore, wobble = 0.05, turf = 0, wide = 56 }) {
  const steps = 96;
  const ground = new Part(name, { rough: 0.95 });
  ground.wide = wide;
  const outlines = list.map(({ at: [x, z], half: [a, b], square = 3 }, number) => {
    // Rounded corners, and an edge that is not drawn with a ruler.
    const edge = (step) => {
      const angle = (step / steps) * TAU;
      const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
      const round = (Math.abs(cos) ** square + Math.abs(sin) ** square) ** (-1 / square);
      const uneven = 1 + wobble * (Math.sin(angle * 3 + number * 2) * 0.6 + Math.sin(angle * 5 + number) * 0.5 + Math.sin(angle * 9 + number * 5) * 0.3);
      return [cos * round * a * uneven, sin * round * b * uneven];
    };
    // `out` meters past the edge.
    const place = (step, out, height) => {
      const [dx, dz] = edge(step);
      const [next, last] = [edge(step + 0.5), edge(step - 0.5)];
      const way = unit([next[1] - last[1], 0, last[0] - next[0]]);
      const waves = 1 + 0.22 * Math.sin((step / steps) * TAU * 4 + number) + 0.1 * Math.sin((step / steps) * TAU * 11);
      return [x + dx + way[0] * out * waves, height, z + dz + way[2] * out * waves];
    };
    const inner = [0.35, 0.7, 0.9].map((share) => (step) => mix([x, 0, z], place(step, 0, 0), share));
    const rows = [...inner, ...shore.map(([out, height]) => (step) => place(step, out, height))];
    const tints = [...inner.map(() => shore[0][2]), ...shore.map(([, , tint]) => tint)].map(color);
    const normal = (row, step) => {
      if (row <= inner.length) return [0, 1, 0];
      const across = sub(rows[Math.min(row + 1, rows.length - 1)](step), rows[row - 1](step));
      const along = sub(rows[row](step + 1), rows[row](step - 1));
      const found = unit(cross(along, across));
      return found[1] < 0 ? scale(found, -1) : found;
    };
    for (let step = 0; step < steps; step++) {
      ground.triangle([[x, 0, z], rows[0](step + 1), rows[0](step)], tints[0], [[0, 1, 0], [0, 1, 0], [0, 1, 0]]);
      for (let row = 0; row + 1 < rows.length; row++) {
        const corners = [[row, step], [row, step + 1], [row + 1, step + 1], [row + 1, step]];
        ground.quad(corners.map(([at, turn]) => rows[at](turn)), corners.map(([at]) => tints[at]), corners.map((corner) => normal(...corner)));
      }
    }
    return Array.from({ length: steps }, (_, step) => {
      const angle = (step / steps) * TAU;
      const [px, , pz] = place(step, turf * (0.7 + 0.5 * Math.sin(angle * 9 + number) + 0.4 * Math.sin(angle * 23)), 0);
      return [px, pz];
    });
  });
  write(name, [ground], levels);
  if (!turf) return;
  const size = 512;
  const [green, sand] = [[73, 138, 51], [140, 96, 62]];
  writePicture(name, size, (px, py) => {
    const at = [px, py].map((value) => ((value + 0.5) / size - 0.5) * wide);
    const depth = Math.max(...outlines.map((line) => depthInside(line, at)));
    return mix(sand, green, clamp((depth / 0.14) * 0.5 + 0.5));
  }, levels);
}

const SAND_SHORE = [
  [0, 0, "#ffffff"], [0.5, -0.07, "#ffffff"], [1, -0.18, "#ffffff"], [1.6, -0.36, "#f2e8d6"], [2.3, -0.62, "#d9cbb4"],
  [3.2, -1.05, "#b9ae93"], [4.6, -1.75, "#93968a"], [6.4, -2.6, "#7f8f86"],
];
const ROCK_SHORE = [
  [0, 0, "#ffffff"], [0.16, -0.12, "#f0ece8"], [0.3, -0.6, "#c9beb6"], [0.75, -1.3, "#8a7468"], [1.2, -2.8, "#6b4438"],
];

// A sheet of ice with holes, from a drawing: one letter is one square meter.
function iceSheet() {
  const drawing = [
    "....################....",
    "..####################..",
    ".######################.",
    "########...#############",
    "#######....#############",
    "#######....######...####",
    "########..#######....###",
    "#################....###",
    "##################..####",
    "########################",
    ".####...###############.",
    "..##.....#############..",
    ".####....##############.",
    ".#######################",
  ];
  const random = randomFrom(5);
  const [columns, rows] = [drawing[0].length, drawing.length];
  // Where squares meet, moved a little. The rim is not drawn with a ruler.
  const knots = Array.from({ length: (columns + 1) * (rows + 1) }, () => [random(-0.24, 0.24), random(-0.24, 0.24)]);
  const knot = (column, row, height, out = 0) => {
    const [dx, dz] = knots[row * (columns + 1) + column];
    const [x, z] = [column - columns / 2 + dx, row - rows / 2 + dz];
    return [x * (1 + out), height, z * (1 + out)];
  };
  const solid = (column, row) => drawing[row]?.[column] === "#";
  const part = new Part("Ice", { rough: 0.2 });
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      if (!solid(column, row)) continue;
      const top = [[column, row], [column, row + 1], [column + 1, row + 1], [column + 1, row]].map(([a, b]) => knot(a, b, 0));
      part.quad(top, color("#ffffff"));
      for (const [side, [dx, dz]] of [[0, [-1, 0]], [1, [0, 1]], [2, [1, 0]], [3, [0, -1]]]) {
        if (solid(column + dx, row + dz)) continue;
        const [a, b] = [top[side], top[(side + 1) % 4]];
        const down = (place) => [place[0], -1, place[2]];
        part.quad([a, down(a), down(b), b], [color("#ffffff"), color("#9fc4dc"), color("#9fc4dc"), color("#ffffff")]);
      }
    }
  }
  write("ice", [part], levels);
}

// Something with an uneven outline that stands in the sea: a flat stone, a floe.
function lump(name, radius, outline, { sides = 11, wobble = 0.12, seed = 3, rough = 0.9 } = {}) {
  const random = randomFrom(seed);
  const reach = Array.from({ length: sides }, () => 1 + random(-wobble, wobble));
  const part = new Part(name, { rough });
  const rows = outline.map(([share, height, tint]) => [radius * share, height, color(tint)]);
  part.lathe(rows, sides, { wobble: (side) => reach[side] });
  const [, top, tint] = rows.at(-1);
  const rim = (side) => {
    const angle = (side / sides) * TAU;
    const far = rows.at(-1)[0] * reach[side % sides];
    return [Math.cos(angle) * far, top, -Math.sin(angle) * far];
  };
  for (let side = 0; side < sides; side++) part.triangle([[0, top, 0], rim(side), rim(side + 1)], tint);
  write(name, [part], levels);
}

// Columns of basalt, as they stand at coasts of lava. `cells` columns wide and
// deep. The tops are nearly flat, so that one box is enough to stand on.
function basalt(name, wide, deep) {
  const random = randomFrom(wide * 7 + deep);
  const part = new Part("Basalt", { rough: 0.88 });
  const radius = 0.56;
  const [gapX, gapZ] = [radius * Math.sqrt(3), radius * 1.5];
  const [columns, rows] = [Math.round((wide - 0.2) / gapX), Math.round((deep - 0.2) / gapZ)];
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const x = (column - (columns - 1) / 2 + (row % 2 ? 0.25 : -0.25)) * gapX;
      const z = (row - (rows - 1) / 2) * gapZ;
      const top = -random(0, 0.07);
      const light = random(0.8, 1.15);
      const [high, low, glow] = [scale(color("#6e6a70"), light), scale(color("#3f3a40"), light), color("#a8431c")];
      const ring = (height, reach) => Array.from({ length: 6 }, (_, side) => {
        const angle = ((side + 0.5) / 6) * TAU;
        return [x + Math.cos(angle) * reach, height, z - Math.sin(angle) * reach];
      });
      const levelsOf = [[top, radius * 0.88], [top - 0.07, radius * 0.985], [top - 2.2, radius * 0.985], [top - 8, radius * 0.985]];
      const tints = [high, high, low, glow];
      const rings = levelsOf.map(([height, reach]) => ring(height, reach));
      for (let side = 0; side < 6; side++) {
        part.triangle([[x, top, z], rings[0][side], rings[0][(side + 1) % 6]], high);
        for (let at = 0; at + 1 < rings.length; at++) {
          const next = (side + 1) % 6;
          part.quad([rings[at][side], rings[at + 1][side], rings[at + 1][next], rings[at][next]], [tints[at], tints[at + 1], tints[at + 1], tints[at]]);
        }
      }
    }
  }
  write(name, [part], levels);
}

// The sea of the last level: a flat square whose picture repeats, dark crust
// with fire in its cracks. The picture is what glows.
function lava() {
  const part = new Part("Lava");
  const [half, pieces] = [90, 12];
  part.wide = 20;
  const at = (index) => -half + (index / pieces) * half * 2;
  for (let row = 0; row < pieces; row++) {
    for (let column = 0; column < pieces; column++) {
      part.quad([[at(column), 0, at(row)], [at(column), 0, at(row + 1)], [at(column + 1), 0, at(row + 1)], [at(column + 1), 0, at(row)]], [1, 1, 1]);
    }
  }
  write("lava", [part], levels);
  const random = randomFrom(12);
  const [size, cells] = [512, 7];
  const spots = Array.from({ length: cells * cells }, () => [random(0.1, 0.9), random(0.1, 0.9), random(0, 1)]);
  const wrap = (value) => (value + cells) % cells;
  writePicture("lava", size, (px, py) => {
    // A bent grid, so that the plates of crust are not straight.
    const [u, v] = [(px / size) * TAU, (py / size) * TAU];
    const x = (px / size) * cells + 0.16 * Math.sin(v * 3) + 0.08 * Math.sin(u * 5 + v * 2);
    const y = (py / size) * cells + 0.16 * Math.sin(u * 2 + 1) + 0.08 * Math.sin(v * 6 - u);
    const [column, row] = [Math.floor(x), Math.floor(y)];
    let [first, second, plate] = [9, 9, 0];
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const spot = spots[wrap(row + dy) * cells + wrap(column + dx)];
        const far = Math.hypot(column + dx + spot[0] - x, row + dy + spot[1] - y);
        if (far < first) [second, first, plate] = [first, far, spot[2]];
        else if (far < second) second = far;
      }
    }
    // 0 in a crack, 1 in the middle of a plate.
    const crust = clamp((second - first - 0.02) / (0.17 + plate * 0.12));
    const hot = (1 - crust) ** 2;
    const dark = mix([26, 14, 14], [52, 24, 18], plate);
    return mix(mix(dark, [255, 92, 12], clamp(hot * 1.5)), [255, 226, 110], clamp(hot * 2.4 - 1.35));
  }, levels);
}

beach();
wall();
islands("islets", [
  { at: [0, 12], half: [6.2, 4.4] }, { at: [13, -1], half: [5.2, 4.6] },
  { at: [-12.5, -4], half: [5.6, 5] }, { at: [1, -16], half: [5.6, 4.2] },
], { shore: SAND_SHORE, turf: 0.45 });
islands("snowfield", [
  { at: [0, 12.5], half: [9.5, 3.6], square: 4 }, { at: [0, -21], half: [9, 3.8], square: 4 },
], { shore: [[0, 0, "#ffffff"], [0.5, -0.1, "#ffffff"], [1.1, -0.34, "#f4f8ff"], [1.8, -0.8, "#cfdcec"], [3.4, -2.6, "#8ba4bd"]] });
islands("ruins", [{ at: [0, 0], half: [15, 12], square: 5 }], { shore: SAND_SHORE, turf: 0.45, wobble: 0.03 });
islands("cinder", [{ at: [0, 13.5], half: [6.5, 3.6], square: 3 }, { at: [0, -17], half: [8, 5], square: 3 }], { shore: ROCK_SHORE });
iceSheet();
lump("stone", 1.25, [[0.7, -1.7, "#5d6470"], [1, -0.9, "#6d7683"], [1.04, -0.3, "#98a2ad"], [0.9, 0, "#b4bdc4"]], { seed: 8 });
lump("floe", 2.1, [[0.7, -0.75, "#7fb2d2"], [0.98, -0.4, "#a9d0e6"], [1, -0.08, "#e6f3fb"], [0.95, 0, "#ffffff"]], { sides: 9, seed: 4, rough: 0.35 });
lump("volcano", 1, [
  [1, 0, "#1d1517"], [0.78, 0.16, "#281c1d"], [0.56, 0.38, "#33221f"], [0.38, 0.62, "#432a24"], [0.24, 0.86, "#5e3024"],
  [0.2, 0.9, "#a8431c"], [0.14, 0.8, "#ff7a1c"],
], { sides: 26, wobble: 0.16, seed: 15 });
lump("slab", 1.7, [[0.62, -0.8, "#7a2c14"], [0.96, -0.36, "#4a4046"], [1, -0.07, "#6e6a70"], [0.95, 0, "#7d787e"]], { sides: 8, wobble: 0.07, seed: 6 });
lump("ice_block", 1.75, [[1.08, -0.5, "#6aa7cc"], [1, 0.4, "#8cc3e0"], [0.98, 1.36, "#cfe8f5"], [0.9, 1.5, "#ffffff"]], { sides: 8, wobble: 0.06, seed: 11, rough: 0.3 });
lump("vent", 0.95, [[1, -0.1, "#3d3438"], [0.82, 0.16, "#57494a"], [0.6, 0.34, "#7a5a4c"], [0.46, 0.32, "#a8431c"], [0.36, 0.08, "#ff7a1c"]], { sides: 12, wobble: 0.09, seed: 2 });
basalt("basalt", 3.4, 3.4);
basalt("basalt_wide", 7, 5.4);
lava();
