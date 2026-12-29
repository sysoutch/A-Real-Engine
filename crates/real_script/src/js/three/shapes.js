// Ready-made shapes, outlines and curves, with the names that three.js has.
import { Box2, MathUtils, Matrix4, Vector2, Vector3 } from "./math.js";
import { BufferGeometry, Float32BufferAttribute } from "./core.js";

const { PI, sin, cos, abs, floor, max, min, sqrt } = Math;
const TURN = PI * 2;

/** Collects corners and triangles. */
class Builder {
  constructor() {
    this.positions = [];
    this.normals = [];
    this.uvs = [];
    this.indices = [];
    this.groups = [];
  }
  get count() { return this.positions.length / 3; }
  /** Returns its number. */
  corner(x, y, z, nx, ny, nz, u, v) {
    this.normals.push(nx, ny, nz);
    this.uvs.push(u, v);
    return this.positions.push(x, y, z) / 3 - 1;
  }
  /** Two triangles for each field of a grid of corners. */
  fields(first, across, down, skip = () => false) {
    for (let y = 0; y < down; y++) {
      for (let x = 0; x < across; x++) {
        const a = first + y * (across + 1) + x;
        const [b, c, d] = [a + across + 1, a + across + 2, a + 1];
        if (!skip(y, 0)) this.indices.push(a, b, d);
        if (!skip(y, 1)) this.indices.push(b, c, d);
      }
    }
  }
  group(start, material) {
    this.groups.push([start, this.indices.length - start, material]);
  }
  into(geometry, type, parameters) {
    geometry.type = type;
    geometry.parameters = parameters;
    if (this.indices.length) geometry.setIndex(this.indices);
    geometry.setAttribute("position", new Float32BufferAttribute(this.positions, 3));
    geometry.setAttribute("normal", new Float32BufferAttribute(this.normals, 3));
    geometry.setAttribute("uv", new Float32BufferAttribute(this.uvs, 2));
    this.groups.forEach((group) => geometry.addGroup(...group));
    return geometry;
  }
}

export class BoxGeometry extends BufferGeometry {
  constructor(width = 1, height = 1, depth = 1, widthSegments = 1, heightSegments = 1, depthSegments = 1) {
    super();
    const made = new Builder();
    // Right, left, top, bottom, front, back: the axis of the side, and which way u and v go.
    const sides = [
      ["x", -1, -1, depth, height, width, depthSegments, heightSegments],
      ["x", 1, -1, depth, height, -width, depthSegments, heightSegments],
      ["y", 1, 1, width, depth, height, widthSegments, depthSegments],
      ["y", 1, -1, width, depth, -height, widthSegments, depthSegments],
      ["z", 1, -1, width, height, depth, widthSegments, heightSegments],
      ["z", -1, -1, width, height, -depth, widthSegments, heightSegments],
    ];
    sides.forEach(([w, du, dv, wide, high, far, across, down], material) => {
      [across, down] = [floor(across), floor(down)];
      const [first, start] = [made.count, made.indices.length];
      const way = far > 0 ? 1 : -1;
      for (let y = 0; y <= down; y++) {
        for (let x = 0; x <= across; x++) {
          const a = ((x / across) * wide - wide / 2) * du, b = ((y / down) * high - high / 2) * dv;
          if (w === "x") made.corner(far / 2, b, a, way, 0, 0, x / across, 1 - y / down);
          else if (w === "y") made.corner(a, far / 2, b, 0, way, 0, x / across, 1 - y / down);
          else made.corner(a, b, far / 2, 0, 0, way, x / across, 1 - y / down);
        }
      }
      made.fields(first, across, down);
      made.group(start, material);
    });
    made.into(this, "BoxGeometry", { width, height, depth, widthSegments, heightSegments, depthSegments });
  }
}

export class PlaneGeometry extends BufferGeometry {
  constructor(width = 1, height = 1, widthSegments = 1, heightSegments = 1) {
    super();
    const made = new Builder();
    const [across, down] = [floor(widthSegments), floor(heightSegments)];
    for (let y = 0; y <= down; y++) {
      for (let x = 0; x <= across; x++) {
        made.corner((x / across - 0.5) * width, (0.5 - y / down) * height, 0, 0, 0, 1, x / across, 1 - y / down);
      }
    }
    made.fields(0, across, down);
    made.into(this, "PlaneGeometry", { width, height, widthSegments, heightSegments });
  }
}

export class SphereGeometry extends BufferGeometry {
  constructor(radius = 1, widthSegments = 32, heightSegments = 16, phiStart = 0, phiLength = TURN, thetaStart = 0, thetaLength = PI) {
    super();
    const made = new Builder();
    const [across, down] = [max(3, floor(widthSegments)), max(2, floor(heightSegments))];
    const end = min(thetaStart + thetaLength, PI);
    for (let y = 0; y <= down; y++) {
      const v = y / down;
      const theta = thetaStart + v * thetaLength;
      // At the poles, the picture is moved by half a field.
      const shift = y === 0 && thetaStart === 0 ? 0.5 / across : y === down && end === PI ? -0.5 / across : 0;
      for (let x = 0; x <= across; x++) {
        const phi = phiStart + (x / across) * phiLength;
        const n = [-cos(phi) * sin(theta), cos(theta), sin(phi) * sin(theta)];
        made.corner(...n.map((part) => part * radius), ...n, x / across + shift, 1 - v);
      }
    }
    made.fields(0, across, down, (y, half) => (half === 0 ? y === 0 && thetaStart <= 0 : y === down - 1 && end >= PI));
    // The first triangle of a field has its long side at the top.
    made.indices = turned(made.indices, across, down, thetaStart <= 0, end >= PI);
    made.into(this, "SphereGeometry", { radius, widthSegments, heightSegments, phiStart, phiLength, thetaStart, thetaLength });
  }
}

/** Fields cut the other way, so that only one triangle ends at each pole. */
function turned(_, across, down, top, bottom) {
  const indices = [];
  for (let y = 0; y < down; y++) {
    for (let x = 0; x < across; x++) {
      const b = y * (across + 1) + x;
      const [a, c, d] = [b + 1, b + across + 1, b + across + 2];
      if (y !== 0 || !top) indices.push(a, b, d);
      if (y !== down - 1 || !bottom) indices.push(b, c, d);
    }
  }
  return indices;
}

export class CylinderGeometry extends BufferGeometry {
  constructor(radiusTop = 1, radiusBottom = 1, height = 1, radialSegments = 32, heightSegments = 1, openEnded = false, thetaStart = 0, thetaLength = TURN) {
    super();
    const made = new Builder();
    const [around, down] = [floor(radialSegments), floor(heightSegments)];
    const slope = (radiusBottom - radiusTop) / height;
    const tilt = 1 / sqrt(1 + slope * slope);
    for (let y = 0; y <= down; y++) {
      const radius = (y / down) * (radiusBottom - radiusTop) + radiusTop;
      for (let x = 0; x <= around; x++) {
        const theta = (x / around) * thetaLength + thetaStart;
        const [s, c] = [sin(theta), cos(theta)];
        made.corner(radius * s, height / 2 - (y / down) * height, radius * c, s * tilt, slope * tilt, c * tilt, x / around, 1 - y / down);
      }
    }
    made.fields(0, around, down, (y, half) => (half === 0 ? y === 0 && radiusTop <= 0 : y === down - 1 && radiusBottom <= 0));
    made.group(0, 0);
    const cap = (radius, up, material) => {
      const start = made.indices.length;
      const middle = made.corner(0, (up * height) / 2, 0, 0, up, 0, 0.5, 0.5);
      for (let x = 0; x <= around; x++) {
        const theta = (x / around) * thetaLength + thetaStart;
        const [s, c] = [sin(theta), cos(theta)];
        const at = made.corner(radius * s, (up * height) / 2, radius * c, 0, up, 0, c * 0.5 + 0.5, s * 0.5 * up + 0.5);
        if (x > 0) made.indices.push(...(up > 0 ? [at - 1, at, middle] : [at, at - 1, middle]));
      }
      made.group(start, material);
    };
    if (!openEnded) {
      if (radiusTop > 0) cap(radiusTop, 1, 1);
      if (radiusBottom > 0) cap(radiusBottom, -1, 2);
    }
    made.into(this, "CylinderGeometry", { radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength });
  }
}

export class ConeGeometry extends CylinderGeometry {
  constructor(radius = 1, height = 1, radialSegments, heightSegments, openEnded, thetaStart, thetaLength) {
    super(0, radius, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength);
    this.type = "ConeGeometry";
    this.parameters = { radius, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength };
  }
}

export class CapsuleGeometry extends BufferGeometry {
  constructor(radius = 1, height = 1, capSegments = 4, radialSegments = 8, heightSegments = 1) {
    super();
    const made = new Builder();
    const [cap, around, middle] = [max(1, floor(capSegments)), max(3, floor(radialSegments)), max(1, floor(heightSegments))];
    // From the bottom up: how far out, how high, and how much it looks up.
    const rows = [];
    for (let i = 0; i <= cap; i++) {
      const angle = (i / cap) * (PI / 2);
      rows.push([sin(angle), -height / 2 - cos(angle) * radius, -cos(angle)]);
    }
    for (let i = 1; i <= middle; i++) rows.push([1, (i / middle - 0.5) * height, 0]);
    for (let i = 1; i <= cap; i++) {
      const angle = (i / cap) * (PI / 2);
      rows.push([cos(angle), height / 2 + sin(angle) * radius, sin(angle)]);
    }
    const total = PI * radius + height;
    let [length, before] = [0, rows[0]];
    for (const row of rows) {
      length += before[2] === 0 && row[2] === 0 ? row[1] - before[1] : (radius * PI) / 2 / cap * (row === before ? 0 : 1);
      before = row;
      for (let x = 0; x <= around; x++) {
        const theta = (x / around) * TURN;
        const [nx, nz] = [-cos(theta) * row[0], sin(theta) * row[0]];
        made.corner(nx * radius, row[1], nz * radius, nx, row[2], nz, x / around, length / total);
      }
    }
    const down = rows.length - 1;
    for (let y = 0; y < down; y++) {
      for (let x = 0; x < around; x++) {
        const a = y * (around + 1) + x;
        const [b, c, d] = [a + 1, a + around + 1, a + around + 2];
        if (y > 0) made.indices.push(a, b, c);
        if (y < down - 1) made.indices.push(b, d, c);
      }
    }
    made.into(this, "CapsuleGeometry", { radius, height, capSegments, radialSegments, heightSegments });
  }
}

export class CircleGeometry extends BufferGeometry {
  constructor(radius = 1, segments = 32, thetaStart = 0, thetaLength = TURN) {
    super();
    const made = new Builder();
    made.corner(0, 0, 0, 0, 0, 1, 0.5, 0.5);
    segments = max(3, segments);
    for (let i = 0; i <= segments; i++) {
      const angle = thetaStart + (i / segments) * thetaLength;
      const [c, s] = [cos(angle), sin(angle)];
      made.corner(radius * c, radius * s, 0, 0, 0, 1, (c + 1) / 2, (s + 1) / 2);
      if (i > 0) made.indices.push(i, i + 1, 0);
    }
    made.into(this, "CircleGeometry", { radius, segments, thetaStart, thetaLength });
  }
}

export class RingGeometry extends BufferGeometry {
  constructor(innerRadius = 0.5, outerRadius = 1, thetaSegments = 32, phiSegments = 1, thetaStart = 0, thetaLength = TURN) {
    super();
    const made = new Builder();
    const [around, out] = [max(3, thetaSegments), max(1, phiSegments)];
    for (let y = 0; y <= out; y++) {
      const radius = innerRadius + (y / out) * (outerRadius - innerRadius);
      for (let x = 0; x <= around; x++) {
        const angle = thetaStart + (x / around) * thetaLength;
        const [a, b] = [radius * cos(angle), radius * sin(angle)];
        made.corner(a, b, 0, 0, 0, 1, (a / outerRadius + 1) / 2, (b / outerRadius + 1) / 2);
      }
    }
    made.fields(0, around, out);
    made.into(this, "RingGeometry", { innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength });
  }
}

export class TorusGeometry extends BufferGeometry {
  constructor(radius = 1, tube = 0.4, radialSegments = 12, tubularSegments = 48, arc = TURN) {
    super();
    const made = new Builder();
    const [across, down] = [floor(tubularSegments), floor(radialSegments)];
    for (let y = 0; y <= down; y++) {
      const v = (y / down) * TURN;
      for (let x = 0; x <= across; x++) {
        const u = (x / across) * arc;
        const n = [cos(v) * cos(u), cos(v) * sin(u), sin(v)];
        const out = radius + tube * cos(v);
        made.corner(out * cos(u), out * sin(u), tube * sin(v), ...n, x / across, y / down);
      }
    }
    for (let y = 1; y <= down; y++) {
      for (let x = 1; x <= across; x++) {
        const a = (across + 1) * y + x - 1;
        const [b, c, d] = [(across + 1) * (y - 1) + x - 1, (across + 1) * (y - 1) + x, (across + 1) * y + x];
        made.indices.push(a, b, d, b, c, d);
      }
    }
    made.into(this, "TorusGeometry", { radius, tube, radialSegments, tubularSegments, arc });
  }
}

/** A tube along a closed or open line of points. */
function tube(made, points, frames, radius, around, closed) {
  points.forEach((point, y) => {
    const [normal, side] = frames[y];
    for (let x = 0; x <= around; x++) {
      const angle = (x / around) * TURN;
      const n = new Vector3().addScaledVector(normal, -cos(angle)).addScaledVector(side, sin(angle)).normalize();
      made.corner(point.x + radius * n.x, point.y + radius * n.y, point.z + radius * n.z, n.x, n.y, n.z, y / (points.length - 1), x / around);
    }
  });
  for (let y = 1; y < points.length; y++) {
    for (let x = 1; x <= around; x++) {
      const a = (around + 1) * (y - 1) + x - 1;
      const [b, c, d] = [(around + 1) * y + x - 1, (around + 1) * y + x, (around + 1) * (y - 1) + x];
      made.indices.push(a, b, d, b, c, d);
    }
  }
}

export class TorusKnotGeometry extends BufferGeometry {
  constructor(radius = 1, thickness = 0.4, tubularSegments = 64, radialSegments = 8, p = 2, q = 3) {
    super();
    const made = new Builder();
    const at = (u) => {
      const turn = (q / p) * u;
      const out = radius * (2 + cos(turn)) * 0.5;
      return new Vector3(out * cos(u), out * sin(u), radius * sin(turn) * 0.5);
    };
    const [points, frames] = [[], []];
    for (let i = 0; i <= tubularSegments; i++) {
      const u = (i / tubularSegments) * p * TURN;
      const [here, next] = [at(u), at(u + 0.01)];
      const ahead = next.clone().sub(here);
      const side = new Vector3().crossVectors(ahead, next.add(here));
      const normal = new Vector3().crossVectors(side, ahead).normalize();
      points.push(here);
      frames.push([normal, side.normalize()]);
    }
    tube(made, points, frames, thickness, radialSegments, true);
    made.into(this, "TorusKnotGeometry", { radius, tube: thickness, tubularSegments, radialSegments, p, q });
  }
}

export class LatheGeometry extends BufferGeometry {
  constructor(points = [new Vector2(0, -0.5), new Vector2(0.5, 0), new Vector2(0, 0.5)], segments = 12, phiStart = 0, phiLength = TURN) {
    super();
    const made = new Builder();
    const slopes = points.map((_, i) => {
      const slope = new Vector2();
      for (const [a, b] of [[points[i - 1], points[i]], [points[i], points[i + 1]]]) {
        if (a && b) slope.add(new Vector2(b.y - a.y, a.x - b.x).normalize());
      }
      return slope.normalize();
    });
    for (let x = 0; x <= segments; x++) {
      const phi = phiStart + (x / segments) * phiLength;
      const [s, c] = [sin(phi), cos(phi)];
      points.forEach((point, y) => {
        const n = slopes[y];
        made.corner(point.x * s, point.y, point.x * c, n.x * s, n.y, n.x * c, x / segments, y / (points.length - 1));
      });
    }
    for (let x = 0; x < segments; x++) {
      for (let y = 0; y < points.length - 1; y++) {
        const a = x * points.length + y;
        const [b, c, d] = [a + points.length, a + points.length + 1, a + 1];
        made.indices.push(a, b, d, c, d, b);
      }
    }
    made.into(this, "LatheGeometry", { points, segments, phiStart, phiLength });
  }
}

export class PolyhedronGeometry extends BufferGeometry {
  constructor(vertices = [], indices = [], radius = 1, detail = 0) {
    super();
    this.type = "PolyhedronGeometry";
    this.parameters = { vertices, indices, radius, detail };
    const positions = [];
    const point = (i) => new Vector3().fromArray(vertices, i * 3);
    const cut = floor(detail) + 1;
    for (let i = 0; i < indices.length; i += 3) {
      const [a, b, c] = [point(indices[i]), point(indices[i + 1]), point(indices[i + 2])];
      const grid = [];
      for (let x = 0; x <= cut; x++) {
        const [from, to] = [a.clone().lerp(c, x / cut), b.clone().lerp(c, x / cut)];
        const rows = cut - x;
        grid.push(Array.from({ length: rows + 1 }, (_, y) => (rows === 0 ? from : from.clone().lerp(to, y / rows))));
      }
      for (let x = 0; x < cut; x++) {
        for (let y = 0; y < 2 * (cut - x) - 1; y++) {
          const k = floor(y / 2);
          const corners = y % 2 === 0
            ? [grid[x][k + 1], grid[x + 1][k], grid[x][k]]
            : [grid[x][k + 1], grid[x + 1][k + 1], grid[x + 1][k]];
          corners.forEach((corner) => positions.push(corner.clone().normalize().multiplyScalar(radius)));
        }
      }
    }
    const uvs = positions.map((p) => {
      const u = Math.atan2(p.z, -p.x) / TURN + 0.5;
      return [u, 1 - (Math.atan2(-p.y, sqrt(p.x * p.x + p.z * p.z)) / PI + 0.5)];
    });
    // Triangles over the seam would show the whole picture backwards.
    for (let i = 0; i < uvs.length; i += 3) {
      const all = [uvs[i][0], uvs[i + 1][0], uvs[i + 2][0]];
      if (max(...all) > 0.9 && min(...all) < 0.1) for (let k = 0; k < 3; k++) if (uvs[i + k][0] < 0.2) uvs[i + k][0] += 1;
    }
    this.setAttribute("position", new Float32BufferAttribute(positions.flatMap((p) => [p.x, p.y, p.z]), 3));
    this.setAttribute("uv", new Float32BufferAttribute(uvs.flat(), 2));
    if (floor(detail) === 0) this.computeVertexNormals();
    else this.setAttribute("normal", new Float32BufferAttribute(positions.flatMap((p) => [p.x / radius, p.y / radius, p.z / radius]), 3));
  }
}

const solid = (type, vertices, indices) => class extends PolyhedronGeometry {
  constructor(radius = 1, detail = 0) {
    super(vertices, indices, radius, detail);
    this.type = type;
    this.parameters = { radius, detail };
  }
};
const G = (1 + sqrt(5)) / 2;
const R = 1 / G;
export const TetrahedronGeometry = solid("TetrahedronGeometry", [1, 1, 1, -1, -1, 1, -1, 1, -1, 1, -1, -1], [2, 1, 0, 0, 3, 2, 1, 3, 0, 2, 3, 1]);
export const OctahedronGeometry = solid(
  "OctahedronGeometry", [1, 0, 0, -1, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 1, 0, 0, -1],
  [0, 2, 4, 0, 4, 3, 0, 3, 5, 0, 5, 2, 1, 2, 5, 1, 5, 3, 1, 3, 4, 1, 4, 2],
);
export const IcosahedronGeometry = solid(
  "IcosahedronGeometry", [-1, G, 0, 1, G, 0, -1, -G, 0, 1, -G, 0, 0, -1, G, 0, 1, G, 0, -1, -G, 0, 1, -G, G, 0, -1, G, 0, 1, -G, 0, -1, -G, 0, 1],
  [0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1],
);
export const DodecahedronGeometry = solid(
  "DodecahedronGeometry",
  [-1, -1, -1, -1, -1, 1, -1, 1, -1, -1, 1, 1, 1, -1, -1, 1, -1, 1, 1, 1, -1, 1, 1, 1, 0, -R, -G, 0, -R, G, 0, R, -G, 0, R, G,
    -R, -G, 0, -R, G, 0, R, -G, 0, R, G, 0, -G, 0, -R, G, 0, -R, -G, 0, R, G, 0, R],
  [3, 11, 7, 3, 7, 15, 3, 15, 13, 7, 19, 17, 7, 17, 6, 7, 6, 15, 17, 4, 8, 17, 8, 10, 17, 10, 6, 8, 0, 16, 8, 16, 2, 8, 2, 10,
    0, 12, 1, 0, 1, 18, 0, 18, 16, 6, 10, 2, 6, 2, 13, 6, 13, 15, 2, 16, 18, 2, 18, 3, 2, 3, 13, 18, 1, 9, 18, 9, 11, 18, 11, 3,
    4, 14, 12, 4, 12, 0, 4, 0, 8, 11, 9, 5, 11, 5, 19, 11, 19, 7, 19, 5, 14, 19, 14, 4, 19, 4, 17, 1, 12, 14, 1, 14, 5, 1, 5, 9],
);

/** Lines where the surface bends, or all lines of a shape. */
export class EdgesGeometry extends BufferGeometry {
  constructor(geometry = null, thresholdAngle = 1) {
    super();
    this.type = "EdgesGeometry";
    this.parameters = { geometry, thresholdAngle };
    if (geometry) this.setAttribute("position", new Float32BufferAttribute(edges(geometry, cos(thresholdAngle * MathUtils.DEG2RAD)), 3));
  }
}
export class WireframeGeometry extends BufferGeometry {
  constructor(geometry = null) {
    super();
    this.type = "WireframeGeometry";
    this.parameters = { geometry };
    if (geometry) this.setAttribute("position", new Float32BufferAttribute(edges(geometry, 2), 3));
  }
}
export function edges(geometry, limit) {
  const { index, attributes: { position } } = geometry;
  const total = index ? index.count : position.count;
  const key = (p) => `${Math.round(p.x * 1e4)},${Math.round(p.y * 1e4)},${Math.round(p.z * 1e4)}`;
  const known = new Map();
  const found = [];
  for (let i = 0; i + 2 < total; i += 3) {
    const p = [0, 1, 2].map((k) => new Vector3().fromBufferAttribute(position, index ? index.getX(i + k) : i + k));
    const keys = p.map(key);
    if (keys[0] === keys[1] || keys[1] === keys[2] || keys[2] === keys[0]) continue;
    const normal = p[2].clone().sub(p[1]).cross(p[0].clone().sub(p[1])).normalize();
    for (let k = 0; k < 3; k++) {
      const next = (k + 1) % 3;
      const back = `${keys[next]}_${keys[k]}`;
      const other = known.get(back);
      if (other) {
        if (normal.dot(other.normal) <= limit) found.push(...p[k], ...p[next]);
        known.set(back, null);
      } else if (other === undefined) {
        known.set(`${keys[k]}_${keys[next]}`, { normal, a: p[k], b: p[next] });
      }
    }
  }
  for (const edge of known.values()) if (edge) found.push(...edge.a, ...edge.b);
  return found;
}

// --------------------------------------------------------------------- curves

export class Curve {
  constructor() {
    this.type = "Curve";
    this.arcLengthDivisions = 200;
  }
  getPointAt(u, to) { return this.getPoint(this.getUtoTmapping(u), to); }
  getPoints(divisions = 5) { return Array.from({ length: divisions + 1 }, (_, i) => this.getPoint(i / divisions)); }
  getSpacedPoints(divisions = 5) { return Array.from({ length: divisions + 1 }, (_, i) => this.getPointAt(i / divisions)); }
  getLength() { return this.getLengths().at(-1); }
  getLengths(divisions = this.arcLengthDivisions) {
    if (this._lengths?.length === divisions + 1 && !this.needsUpdate) return this._lengths;
    this.needsUpdate = false;
    let [before, sum] = [this.getPoint(0), 0];
    this._lengths = [0];
    for (let i = 1; i <= divisions; i++) {
      const next = this.getPoint(i / divisions);
      this._lengths.push((sum += next.distanceTo(before)));
      before = next;
    }
    return this._lengths;
  }
  updateArcLengths() {
    this.needsUpdate = true;
    this.getLengths();
  }
  getUtoTmapping(u, distance) {
    const lengths = this.getLengths();
    const wanted = distance ?? u * lengths.at(-1);
    let [low, high] = [0, lengths.length - 1];
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (lengths[middle] <= wanted) low = middle;
      else high = middle - 1;
    }
    if (low === lengths.length - 1) return 1;
    const span = lengths[low + 1] - lengths[low];
    return (low + (span > 0 ? (wanted - lengths[low]) / span : 0)) / (lengths.length - 1);
  }
  getTangent(t, to) {
    const [a, b] = [this.getPoint(max(0, t - 0.0001)), this.getPoint(min(1, t + 0.0001))];
    return (to ?? new a.constructor()).copy(b).sub(a).normalize();
  }
  getTangentAt(u, to) { return this.getTangent(this.getUtoTmapping(u), to); }
  computeFrenetFrames(segments, closed = false) {
    const tangents = Array.from({ length: segments + 1 }, (_, i) => this.getTangentAt(i / segments, new Vector3()));
    const first = tangents[0];
    const [x, y, z] = [abs(first.x), abs(first.y), abs(first.z)];
    const least = x <= y && x <= z ? new Vector3(1, 0, 0) : y <= z ? new Vector3(0, 1, 0) : new Vector3(0, 0, 1);
    const side = new Vector3().crossVectors(first, least).normalize();
    const normals = [new Vector3().crossVectors(first, side)];
    const turn = new Matrix4();
    for (let i = 1; i <= segments; i++) {
      const normal = normals[i - 1].clone();
      const axis = new Vector3().crossVectors(tangents[i - 1], tangents[i]);
      if (axis.length() > Number.EPSILON) {
        const angle = Math.acos(MathUtils.clamp(tangents[i - 1].dot(tangents[i]), -1, 1));
        normal.applyMatrix4(turn.makeRotationAxis(axis.normalize(), angle));
      }
      normals.push(normal);
    }
    if (closed) {
      let angle = Math.acos(MathUtils.clamp(normals[0].dot(normals[segments]), -1, 1)) / segments;
      if (first.dot(new Vector3().crossVectors(normals[0], normals[segments])) > 0) angle = -angle;
      normals.forEach((normal, i) => normal.applyMatrix4(turn.makeRotationAxis(tangents[i], angle * i)));
    }
    return { tangents, normals, binormals: tangents.map((t, i) => new Vector3().crossVectors(t, normals[i])) };
  }
  clone() { return new this.constructor().copy(this); }
  copy(source) {
    for (const [name, value] of Object.entries(source)) {
      this[name] = value?.clone ? value.clone() : Array.isArray(value) ? value.map((one) => one?.clone?.() ?? one) : value;
    }
    return this;
  }
}

const mixed = (parts, weights, to) => {
  to.setScalar(0);
  parts.forEach((part, i) => to.addScaledVector(part, weights[i]));
  return to;
};
function bezier(name, count, flat, weights) {
  const Vector = flat ? Vector2 : Vector3;
  const names = count === 2 ? ["v1", "v2"] : ["v0", "v1", "v2", "v3"].slice(0, count);
  const made = {
    [name]: class extends Curve {
      constructor(...points) {
        super();
        this.type = name;
        names.forEach((key, i) => (this[key] = points[i] ?? new Vector()));
      }
      getPoint(t, to = new Vector()) { return mixed(names.map((key) => this[key]), weights(t), to); }
    },
  }[name];
  made.prototype[`is${name}`] = true;
  return made;
}
const line = (t) => [1 - t, t];
const quadratic = (t) => [(1 - t) ** 2, 2 * (1 - t) * t, t * t];
const cubic = (t) => [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3];
export const LineCurve = bezier("LineCurve", 2, true, line);
export const LineCurve3 = bezier("LineCurve3", 2, false, line);
export const QuadraticBezierCurve = bezier("QuadraticBezierCurve", 3, true, quadratic);
export const QuadraticBezierCurve3 = bezier("QuadraticBezierCurve3", 3, false, quadratic);
export const CubicBezierCurve = bezier("CubicBezierCurve", 4, true, cubic);
export const CubicBezierCurve3 = bezier("CubicBezierCurve3", 4, false, cubic);

export class EllipseCurve extends Curve {
  constructor(aX = 0, aY = 0, xRadius = 1, yRadius = 1, aStartAngle = 0, aEndAngle = TURN, aClockwise = false, aRotation = 0) {
    super();
    Object.assign(this, { type: "EllipseCurve", aX, aY, xRadius, yRadius, aStartAngle, aEndAngle, aClockwise, aRotation });
  }
  getPoint(t, to = new Vector2()) {
    let way = this.aEndAngle - this.aStartAngle;
    const same = abs(way) < Number.EPSILON;
    way = MathUtils.euclideanModulo(way, TURN);
    if (way < Number.EPSILON) way = same ? 0 : TURN;
    if (this.aClockwise && !same) way = way === TURN ? -TURN : way - TURN;
    const angle = this.aStartAngle + t * way;
    to.set(this.xRadius * cos(angle), this.yRadius * sin(angle));
    if (this.aRotation) to.rotateAround(new Vector2(), this.aRotation);
    return to.set(to.x + this.aX, to.y + this.aY);
  }
}
export class ArcCurve extends EllipseCurve {
  constructor(x, y, radius, start, end, clockwise) {
    super(x, y, radius, radius, start, end, clockwise);
    this.type = "ArcCurve";
  }
}

/** A smooth line through four points: the part between the middle ones. */
function through(p0, p1, p2, p3, t, [a, b, c]) {
  const slope1 = ((p1 - p0) / a - (p2 - p0) / (a + b) + (p2 - p1) / b) * b;
  const slope2 = ((p2 - p1) / b - (p3 - p1) / (b + c) + (p3 - p2) / c) * b;
  const [t2, t3] = [t * t, t * t * t];
  return p1 + slope1 * t + (-3 * p1 + 3 * p2 - 2 * slope1 - slope2) * t2 + (2 * p1 - 2 * p2 + slope1 + slope2) * t3;
}
export class CatmullRomCurve3 extends Curve {
  constructor(points = [], closed = false, curveType = "centripetal", tension = 0.5) {
    super();
    Object.assign(this, { type: "CatmullRomCurve3", points, closed, curveType, tension });
  }
  getPoint(t, to = new Vector3()) {
    const { points, closed } = this;
    const count = points.length;
    const at = (count - (closed ? 0 : 1)) * t;
    let first = floor(at);
    let part = at - first;
    if (closed) first += first > 0 ? 0 : (floor(abs(first) / count) + 1) * count;
    else if (part === 0 && first === count - 1) [first, part] = [count - 2, 1];
    const p0 = closed || first > 0 ? points[(first - 1 + count) % count] : points[0].clone().multiplyScalar(2).sub(points[1]);
    const [p1, p2] = [points[first % count], points[(first + 1) % count]];
    const p3 = closed || first + 2 < count ? points[(first + 2) % count] : points[count - 1].clone().multiplyScalar(2).sub(points[count - 2]);
    if (this.curveType === "catmullrom") {
      const slope = (a, b) => this.tension * (b - a);
      const one = (a, b, c, d) => {
        const [s1, s2] = [slope(a, c), slope(b, d)];
        return b + s1 * part + (-3 * b + 3 * c - 2 * s1 - s2) * part ** 2 + (2 * b - 2 * c + s1 + s2) * part ** 3;
      };
      return to.set(one(p0.x, p1.x, p2.x, p3.x), one(p0.y, p1.y, p2.y, p3.y), one(p0.z, p1.z, p2.z, p3.z));
    }
    const power = this.curveType === "chordal" ? 0.5 : 0.25;
    let [a, b, c] = [[p0, p1], [p1, p2], [p2, p3]].map(([p, q]) => p.distanceToSquared(q) ** power);
    if (b < 1e-4) b = 1;
    if (a < 1e-4) a = b;
    if (c < 1e-4) c = b;
    const one = (key) => through(p0[key], p1[key], p2[key], p3[key], part, [a, b, c]);
    return to.set(one("x"), one("y"), one("z"));
  }
}
CatmullRomCurve3.prototype.isCatmullRomCurve3 = true;

export class SplineCurve extends Curve {
  constructor(points = []) {
    super();
    this.type = "SplineCurve";
    this.points = points;
  }
  getPoint(t, to = new Vector2()) {
    const { points } = this;
    const at = (points.length - 1) * t;
    const first = min(floor(at), points.length - 2);
    const part = at - first;
    const p = [points[max(0, first - 1)], points[first], points[first + 1], points[min(points.length - 1, first + 2)]];
    const one = (key) => {
      const [a, b, c, d] = p.map((point) => point[key]);
      const [s1, s2] = [(c - a) / 2, (d - b) / 2];
      return (2 * b - 2 * c + s1 + s2) * part ** 3 + (-3 * b + 3 * c - 2 * s1 - s2) * part ** 2 + s1 * part + b;
    };
    return to.set(one("x"), one("y"));
  }
}

export class CurvePath extends Curve {
  constructor() {
    super();
    this.type = "CurvePath";
    this.curves = [];
    this.autoClose = false;
  }
  add(curve) { this.curves.push(curve); }
  closePath() {
    const [start, end] = [this.curves[0].getPoint(0), this.curves.at(-1).getPoint(1)];
    if (!start.equals(end)) this.curves.push(new (start.isVector2 ? LineCurve : LineCurve3)(end, start));
    return this;
  }
  getCurveLengths() {
    let sum = 0;
    return this.curves.map((curve) => (sum += curve.getLength()));
  }
  getLength() { return this.getCurveLengths().at(-1) ?? 0; }
  getPoint(t, to) {
    const lengths = this.getCurveLengths();
    const wanted = t * lengths.at(-1);
    const i = lengths.findIndex((length) => length >= wanted);
    const curve = this.curves[i];
    if (!curve) return null;
    const own = curve.getLength();
    return curve.getPointAt(own === 0 ? 0 : 1 - (lengths[i] - wanted) / own, to);
  }
  getPoints(divisions = 12) {
    const points = [];
    for (const curve of this.curves) {
      const parts = curve.isLineCurve || curve.isLineCurve3 ? 1 : curve.type === "EllipseCurve" ? divisions * 2 : curve.points ? divisions * curve.points.length : divisions;
      for (const point of curve.getPoints(parts)) if (!points.at(-1)?.equals(point)) points.push(point);
    }
    if (this.autoClose && points.length > 1 && !points.at(-1).equals(points[0])) points.push(points[0]);
    return points;
  }
}

export class Path extends CurvePath {
  constructor(points) {
    super();
    this.type = "Path";
    this.currentPoint = new Vector2();
    if (points) this.setFromPoints(points);
  }
  _add(curve, x, y) {
    this.curves.push(curve);
    this.currentPoint.set(x, y);
    return this;
  }
  setFromPoints(points) {
    this.moveTo(points[0].x, points[0].y);
    points.slice(1).forEach((point) => this.lineTo(point.x, point.y));
    return this;
  }
  moveTo(x, y) {
    this.currentPoint.set(x, y);
    return this;
  }
  lineTo(x, y) { return this._add(new LineCurve(this.currentPoint.clone(), new Vector2(x, y)), x, y); }
  quadraticCurveTo(a, b, x, y) {
    return this._add(new QuadraticBezierCurve(this.currentPoint.clone(), new Vector2(a, b), new Vector2(x, y)), x, y);
  }
  bezierCurveTo(a, b, c, d, x, y) {
    return this._add(new CubicBezierCurve(this.currentPoint.clone(), new Vector2(a, b), new Vector2(c, d), new Vector2(x, y)), x, y);
  }
  splineThru(points) {
    const last = points.at(-1);
    return this._add(new SplineCurve([this.currentPoint.clone(), ...points]), last.x, last.y);
  }
  arc(x, y, radius, start, end, clockwise) {
    return this.absarc(x + this.currentPoint.x, y + this.currentPoint.y, radius, start, end, clockwise);
  }
  absarc(x, y, radius, start, end, clockwise) { return this.absellipse(x, y, radius, radius, start, end, clockwise); }
  ellipse(x, y, rx, ry, start, end, clockwise, turn) {
    return this.absellipse(x + this.currentPoint.x, y + this.currentPoint.y, rx, ry, start, end, clockwise, turn);
  }
  absellipse(x, y, rx, ry, start, end, clockwise, turn) {
    const curve = new EllipseCurve(x, y, rx, ry, start, end, clockwise, turn);
    const first = curve.getPoint(0);
    if (this.curves.length > 0 && !first.equals(this.currentPoint)) this.lineTo(first.x, first.y);
    const last = curve.getPoint(1);
    return this._add(curve, last.x, last.y);
  }
}

export class Shape extends Path {
  constructor(points) {
    super(points);
    this.type = "Shape";
    this.holes = [];
  }
  getPointsHoles(divisions) { return this.holes.map((hole) => hole.getPoints(divisions)); }
  extractPoints(divisions) { return { shape: this.getPoints(divisions), holes: this.getPointsHoles(divisions) }; }
}

export const ShapeUtils = {
  area(points) {
    let sum = 0;
    points.forEach((q, i) => {
      const p = points[(i || points.length) - 1];
      sum += p.x * q.y - q.x * p.y;
    });
    return sum / 2;
  },
  isClockWise: (points) => ShapeUtils.area(points) < 0,
  /** Cuts a shape with holes into triangles, by taking off one ear at a time. */
  triangulateShape(contour, holes) {
    const drop = (points) => { if (points.length > 2 && points.at(-1).equals(points[0])) points.pop(); };
    drop(contour);
    holes.forEach(drop);
    const all = [...contour, ...holes.flat()];
    const range = (from, count) => Array.from({ length: count }, (_, i) => from + i);
    let ring = range(0, contour.length);
    if (ShapeUtils.isClockWise(contour)) ring.reverse();
    let from = contour.length;
    const inner = holes.map((hole) => {
      const own = range(from, hole.length);
      from += hole.length;
      if (!ShapeUtils.isClockWise(hole)) own.reverse();
      return own;
    });
    const cross = (a, b, c) => (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    const crosses = (a, b, c, d) => cross(a, b, c) * cross(a, b, d) < 0 && cross(c, d, a) * cross(c, d, b) < 0;
    // Each hole is joined to the outline by a cut that nothing is in the way of.
    inner.sort((a, b) => max(...b.map((i) => all[i].x)) - max(...a.map((i) => all[i].x)));
    inner.forEach((own, nth) => {
      const start = own.reduce((best, i, k) => (all[i].x > all[own[best]].x ? k : best), 0);
      const point = all[own[start]];
      const lines = [ring, ...inner.slice(nth)].flatMap((loop) => loop.map((i, k) => [all[i], all[loop[(k + 1) % loop.length]]]));
      const order = range(0, ring.length).sort((a, b) => all[ring[a]].distanceToSquared(point) - all[ring[b]].distanceToSquared(point));
      const free = order.find((k) => {
        const [before, here, after] = [all[ring[(k + ring.length - 1) % ring.length]], all[ring[k]], all[ring[(k + 1) % ring.length]]];
        const bulges = cross(before, here, after) >= 0;
        const [left, right] = [cross(here, after, point) >= 0, cross(before, here, point) >= 0];
        return (bulges ? left && right : left || right) && !lines.some(([a, b]) => crosses(here, point, a, b));
      }) ?? order[0];
      const loop = [...own.slice(start), ...own.slice(0, start)];
      ring = [...ring.slice(0, free + 1), ...loop, loop[0], ...ring.slice(free)];
    });
    const faces = [];
    let misses = 0;
    let k = 0;
    while (ring.length > 2) {
      k %= ring.length;
      const [ia, ib, ic] = [ring[(k + ring.length - 1) % ring.length], ring[k], ring[(k + 1) % ring.length]];
      const [a, b, c] = [all[ia], all[ib], all[ic]];
      const turn = cross(a, b, c);
      const same = (p) => p.equals(a) || p.equals(b) || p.equals(c);
      const blocked = turn > 0 && ring.some((i) => {
        const p = all[i];
        return !same(p) && cross(a, b, p) >= 0 && cross(b, c, p) >= 0 && cross(c, a, p) >= 0;
      });
      if ((turn > 1e-14 && !blocked) || abs(turn) <= 1e-14 || misses > ring.length) {
        if (abs(turn) > 1e-14) faces.push([ia, ib, ic]);
        ring.splice(k, 1);
        misses = 0;
      } else {
        misses++;
        k++;
      }
    }
    return faces;
  },
};

export class ShapeGeometry extends BufferGeometry {
  constructor(shapes = new Shape([new Vector2(0, 0.5), new Vector2(-0.5, -0.5), new Vector2(0.5, -0.5)]), curveSegments = 12) {
    super();
    const made = new Builder();
    const several = Array.isArray(shapes);
    (several ? shapes : [shapes]).forEach((shape, material) => {
      const [first, start] = [made.count, made.indices.length];
      const { shape: outline, holes } = shape.extractPoints(curveSegments);
      const faces = ShapeUtils.triangulateShape(outline, holes);
      [...outline, ...holes.flat()].forEach((p) => made.corner(p.x, p.y, 0, 0, 0, 1, p.x, p.y));
      faces.forEach((face) => made.indices.push(...face.map((i) => first + i)));
      if (several) made.group(start, material);
    });
    made.into(this, "ShapeGeometry", { shapes, curveSegments });
  }
}

export class ExtrudeGeometry extends BufferGeometry {
  constructor(shapes = new Shape([new Vector2(0.5, 0.5), new Vector2(-0.5, 0.5), new Vector2(-0.5, -0.5), new Vector2(0.5, -0.5)]), options = {}) {
    super();
    const made = new Builder();
    (Array.isArray(shapes) ? shapes : [shapes]).forEach((shape) => this._extrude(made, shape, options));
    made.into(this, "ExtrudeGeometry", { shapes, options });
    this.computeVertexNormals();
  }
  _extrude(made, shape, options) {
    const { curveSegments = 12, steps = 1, depth = 1, bevelEnabled = true, extrudePath } = options;
    const bevel = bevelEnabled && !extrudePath;
    const thick = bevel ? options.bevelThickness ?? 0.2 : 0;
    const wide = bevel ? options.bevelSize ?? thick - 0.1 : 0;
    const offset = bevel ? options.bevelOffset ?? 0 : 0;
    const rounds = bevel ? options.bevelSegments ?? 3 : 0;
    const { shape: outline, holes } = shape.extractPoints(curveSegments);
    if (ShapeUtils.isClockWise(outline)) outline.reverse();
    holes.forEach((hole) => { if (!ShapeUtils.isClockWise(hole)) hole.reverse(); });
    const faces = ShapeUtils.triangulateShape(outline, holes);
    const loops = [outline, ...holes];
    // Which way each corner moves when the outline grows.
    const ways = loops.map((loop) => loop.map((p, i) => {
      const [a, b] = [loop[(i + loop.length - 1) % loop.length], loop[(i + 1) % loop.length]];
      const [d, e] = [p.clone().sub(a).normalize(), b.clone().sub(p).normalize()];
      const out = new Vector2(d.y + e.y, -d.x - e.x);
      const length = out.lengthSq();
      return length < 1e-6 ? new Vector2(d.y, -d.x) : out.multiplyScalar(min(2 / length, 1.5));
    }));
    const frames = extrudePath?.computeFrenetFrames(steps, false);
    const points = extrudePath?.getSpacedPoints(steps);
    // Slices from the back to the front: how far out, and where.
    const slices = [];
    for (let i = 0; i < rounds; i++) {
      const t = i / rounds;
      slices.push([wide * sin((t * PI) / 2) + offset, -thick * cos((t * PI) / 2)]);
    }
    for (let i = 0; i <= steps; i++) slices.push([wide + offset, (i / steps) * depth, i]);
    for (let i = rounds - 1; i >= 0; i--) {
      const t = i / rounds;
      slices.push([wide * sin((t * PI) / 2) + offset, depth + thick * cos((t * PI) / 2)]);
    }
    const place = (loop, i, [grow, z, step]) => {
      const p = loops[loop][i].clone().addScaledVector(ways[loop][i], grow);
      if (!frames) return [p.x, p.y, z];
      return points[step].clone().addScaledVector(frames.normals[step], p.x).addScaledVector(frames.binormals[step], p.y).toArray();
    };
    const put = (p, u, v) => made.corner(...p, 0, 0, 1, u, v);
    const start = made.indices.length;
    const flat = loops.flatMap((loop, l) => loop.map((_, i) => [l, i]));
    for (const [slice, order] of [[slices[0], [2, 1, 0]], [slices.at(-1), [0, 1, 2]]]) {
      for (const face of faces) {
        for (const k of order) {
          const p = place(...flat[face[k]], slice);
          made.indices.push(put(p, p[0], p[1]));
        }
      }
    }
    made.group(start, 0);
    const side = made.indices.length;
    loops.forEach((loop, l) => {
      for (let i = 0; i < loop.length; i++) {
        const next = (i + 1) % loop.length;
        for (let s = 0; s + 1 < slices.length; s++) {
          const [a, b, c, d] = [place(l, i, slices[s]), place(l, next, slices[s]), place(l, next, slices[s + 1]), place(l, i, slices[s + 1])];
          const across = abs(a[1] - b[1]) < abs(a[0] - b[0]) ? 0 : 1;
          const [ka, kb, kc, kd] = [a, b, c, d].map((p) => put(p, p[across], 1 - p[2]));
          made.indices.push(ka, kb, kd, kb, kc, kd);
        }
      }
    });
    made.group(side, 1);
  }
}

export class TubeGeometry extends BufferGeometry {
  constructor(path = new QuadraticBezierCurve3(new Vector3(-1, -1, 0), new Vector3(-1, 1, 0), new Vector3(1, 1, 0)), tubularSegments = 64, radius = 1, radialSegments = 8, closed = false) {
    super();
    const made = new Builder();
    const frames = path.computeFrenetFrames(tubularSegments, closed);
    const points = Array.from({ length: tubularSegments + 1 }, (_, i) => path.getPointAt(i / tubularSegments));
    if (closed) points[tubularSegments] = points[0].clone();
    tube(made, points, points.map((_, i) => [frames.normals[i], frames.binormals[i]]), radius, radialSegments, closed);
    made.into(this, "TubeGeometry", { path, tubularSegments, radius, radialSegments, closed });
    Object.assign(this, frames);
  }
}

export { Box2 };
