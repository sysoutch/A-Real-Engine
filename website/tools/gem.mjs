// The logo: a cut gem, seen from a little above and to the side. It is a real
// shape with a flat top, a ring of slanted faces and a point below, and light
// comes from the top left. Everything that shows the logo is made from it: the
// drawings of the website, the page icons, the letters, and the editor's
// crates/real_editor/src/gem.rs. update.mjs writes them all.

const SIDES = 7;
// Radius and height of the rings, and how deep the point lies.
const TOP = [0.58, 0.5];
const EDGE = [1, 0.08];
const POINT = -1.34;
// Degrees.
const TURN = 45;
const FROM_ABOVE = 30;
const TILT = -12;
const LIGHT = [-0.8, 0.62, 0.3];
// From the face in the deepest shade to the brightest one, in even steps, as
// flat faces with nearly the same color would melt into one at a small size.
const DARKEST = 32;
const BRIGHTEST = 85;
/** The drawing is this wide and high, with this much room around the gem. */
export const SIZE = 64;
const ROOM = 3;
/** Gold. */
export const HUE = 44;

const radians = (degrees) => (degrees * Math.PI) / 180;
const minus = (a, b) => a.map((value, k) => value - b[k]);
const cross = ([a, b, c], [x, y, z]) => [b * z - c * y, c * x - a * z, a * y - b * x];
const unit = (v) => v.map((value) => value / Math.hypot(...v));
const dot = (a, b) => a.reduce((sum, value, k) => sum + value * b[k], 0);

const corner = ([radius, height], side) => {
  const angle = radians((360 / SIDES) * side + TURN);
  return [Math.sin(angle) * radius, height, Math.cos(angle) * radius];
};
const ring = (sizes) => Array.from({ length: SIDES }, (_, side) => corner(sizes, side));

// As the camera sees it: x to the right, y up, z towards the camera.
function seen([x, y, z]) {
  const [sin, cos] = [Math.sin(radians(FROM_ABOVE)), Math.cos(radians(FROM_ABOVE))];
  const [up, near] = [y * cos - z * sin, y * sin + z * cos];
  const [slant, straight] = [Math.sin(radians(-TILT)), Math.cos(radians(-TILT))];
  return [x * straight - up * slant, x * slant + up * straight, near];
}

function build() {
  const top = ring(TOP);
  const edge = ring(EDGE);
  const next = (side) => (side + 1) % SIDES;
  const solid = [top];
  for (let side = 0; side < SIDES; side++) solid.push([top[side], edge[side], edge[next(side)], top[next(side)]]);
  for (let side = 0; side < SIDES; side++) solid.push([edge[side], [0, POINT, 0], edge[next(side)]]);
  const light = unit(LIGHT);
  const shown = solid
    .map((points) => points.map(seen))
    .map((points) => ({ points, normal: unit(cross(minus(points[1], points[0]), minus(points[2], points[0]))) }))
    .filter(({ normal }) => normal[2] > 0.001)
    .map(({ points, normal }) => ({ points, bright: dot(normal, light) }));
  // Into the middle of the square, y down.
  const all = shown.flatMap(({ points }) => points);
  const [left, right, low, high] = [0, 1].flatMap((k) => [Math.min(...all.map((p) => p[k])), Math.max(...all.map((p) => p[k]))]);
  const scale = (SIZE - 2 * ROOM) / Math.max(right - left, high - low);
  const place = ([x, y]) => [
    SIZE / 2 + (x - (left + right) / 2) * scale,
    SIZE / 2 - (y - (low + high) / 2) * scale,
  ].map((value) => Math.round(value * 100) / 100);
  const order = shown.map(({ bright }) => bright).sort((a, b) => a - b);
  return shown.map(({ points, bright }) => {
    // Flat colors: from a deep, slightly redder shade to nearly white.
    const share = order.indexOf(bright) / (order.length - 1);
    return {
      points: points.map(place),
      saturation: Math.round(80 + 14 * share),
      lightness: Math.round(DARKEST + (BRIGHTEST - DARKEST) * share),
      turn: Math.round(12 * (1 - share) ** 1.5),
    };
  });
}
export const faces = build();

const name = (point) => point.join();
const sidesOf = ({ points }) => points.map((from, k) => [from, points[(k + 1) % points.length]]);
const other = (from, to) => faces.findIndex((face) => sidesOf(face).some(([a, b]) => name(a) === name(to) && name(b) === name(from)));
const outer = new Set(faces.flatMap(sidesOf).filter((side) => other(...side) < 0).flat().map(name));
/** Lines between two faces. They lie below the faces and close the hairline that
 * shows between two smooth edges. They end a little before the outline, where
 * they would stick out, and reach a little beyond the corners inside. */
export const seams = faces.flatMap((face, index) => sidesOf(face).flatMap(([from, to]) => {
  const neighbour = other(from, to);
  if (neighbour < index) return [];
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const end = (a, b) => {
    const share = (outer.has(name(a)) ? 1.2 : -0.4) / length;
    return a.map((value, axis) => Math.round((value + (b[axis] - value) * share) * 100) / 100);
  };
  return [{ from: end(from, to), to: end(to, from), faces: [index, neighbour] }];
}));

function inside([x, y], points) {
  return points.every(([ax, ay], k) => {
    const [bx, by] = points[(k + 1) % points.length];
    return (bx - ax) * (y - ay) - (by - ay) * (x - ax) <= 0;
  });
}

/** The gem in letters, `rows` high: for every row its letters, and the number of
 * the face that each lies on. Letters are half as wide as high. */
export function letters(rows, ramp) {
  const xs = faces.flatMap(({ points }) => points.map(([x]) => x));
  const ys = faces.flatMap(({ points }) => points.map(([, y]) => y));
  const [left, right, up, down] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const high = (down - up) / rows;
  const columns = Math.ceil((right - left) / (high / 2));
  const start = (left + right - (columns * high) / 2) / 2;
  const PARTS = 8;
  return Array.from({ length: rows }, (_, row) => {
    let [text, numbers] = ["", ""];
    for (let column = 0; column < columns; column++) {
      const found = faces.map(() => 0);
      for (let k = 0; k < PARTS * PARTS; k++) {
        const point = [start + (column + ((k % PARTS) + 0.5) / PARTS) * (high / 2), up + (row + (Math.floor(k / PARTS) + 0.5) / PARTS) * high];
        const face = faces.findIndex(({ points }) => inside(point, points));
        if (face >= 0) found[face]++;
      }
      const covered = found.reduce((sum, count) => sum + count, 0) / PARTS ** 2;
      const face = found.indexOf(Math.max(...found));
      if (covered < 0.2) [text, numbers] = [text + " ", numbers + " "];
      else {
        const share = Math.min(1, (faces[face].lightness - 25) / 60) * Math.min(1, covered * 1.3);
        text += ramp[Math.max(0, Math.min(ramp.length - 1, Math.round(share * (ramp.length - 1))))];
        numbers += face.toString(16);
      }
    }
    return [text, numbers];
  });
}

// Letters from faint to dense.
const FEW = "+*?S#%";
const MANY = "codxkO0KXNM";
/** For the logo in a bar, and for the large one in its menu. */
export const small = letters(4, FEW);
export const large = letters(12, MANY);

/** The same for the editor. */
export function rust() {
  const number = (value) => (Number.isInteger(value) ? `${value}.0` : String(value));
  const share = (value) => number(value / 100);
  const at = (point) => `[${point.map(number).join(", ")}]`;
  const list = (rows) => rows.map(([text, on]) => `    [${JSON.stringify(text)}, ${JSON.stringify(on)}],`).join("\n");
  return `//! Written by website/tools/gem.mjs, which has the shape of the gem. Change it
//! there, then run \`node website/tools/update.mjs\`.

use super::logo::{Face, Seam};

pub(super) const FACES: [Face; ${faces.length}] = [
${faces.map((face) => `    Face {
        points: &[
${face.points.map((point) => `            ${at(point)},`).join("\n")}
        ],
        saturation: ${share(face.saturation)},
        lightness: ${share(face.lightness)},
        turn: ${number(face.turn)},
    },`).join("\n")}
];

pub(super) const SEAMS: [Seam; ${seams.length}] = [
${seams.map(({ from, to, faces: [one, other] }) => `    Seam {
        ends: [${at(from)}, ${at(to)}],
        faces: [${one}, ${other}],
    },`).join("\n")}
];

pub(super) const SMALL: [[&str; 2]; ${small.length}] = [
${list(small)}
];

pub(super) const LARGE: [[&str; 2]; ${large.length}] = [
${list(large)}
];
`;
}
