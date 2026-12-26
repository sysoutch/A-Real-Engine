// Everything that `import … from "three"` can bring.
import { Box3, Color, Matrix4, Vector3 } from "./math.js";
import {
  BufferGeometry, Float32BufferAttribute, Line, LineBasicMaterial, LineSegments, Mesh, MeshBasicMaterial, Object3D,
} from "./core.js";
import { ConeGeometry, OctahedronGeometry, SphereGeometry, WireframeGeometry } from "./shapes.js";

export * from "./math.js";
export * from "./core.js";
export * from "./shapes.js";
export * from "./animation.js";
export * from "./loaders.js";
export * from "./render.js";
export { ShaderLib, UniformsLib, UniformsUtils } from "./programs.js";
export { ShaderChunk } from "./chunks.js";

// The materials that three.js has for its own shader language work as the usual
// ones, as long as only their colors and images are used.
export {
  LineBasicMaterial as LineBasicNodeMaterial, MeshBasicMaterial as MeshBasicNodeMaterial,
  MeshLambertMaterial as MeshLambertNodeMaterial, MeshPhongMaterial as MeshPhongNodeMaterial,
  MeshPhysicalMaterial as MeshPhysicalNodeMaterial, MeshStandardMaterial as MeshStandardNodeMaterial,
  MeshToonMaterial as MeshToonNodeMaterial, PointsMaterial as PointsNodeMaterial, SpriteMaterial as SpriteNodeMaterial,
} from "./core.js";

// -------------------------------------------------------------------- helpers

/** A shape of lines: pairs of points, and a color for each if they differ. */
function linesOf(points, paint) {
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(points, 3));
  if (paint) geometry.setAttribute("color", new Float32BufferAttribute(paint, 3));
  return geometry;
}
const material = (color) => new LineBasicMaterial(color === undefined ? { vertexColors: true } : { color });

export class GridHelper extends LineSegments {
  constructor(size = 10, divisions = 10, center = 0x444444, others = 0x888888) {
    const [half, points, paint] = [size / 2, [], []];
    const [first, second] = [new Color(center), new Color(others)];
    for (let i = 0; i <= divisions; i++) {
      const k = -half + (size * i) / divisions;
      points.push(-half, 0, k, half, 0, k, k, 0, -half, k, 0, half);
      const color = i === divisions / 2 ? first : second;
      for (let n = 0; n < 4; n++) paint.push(...color);
    }
    super(linesOf(points, paint), material());
    this.type = "GridHelper";
  }
}
export class PolarGridHelper extends LineSegments {
  constructor(radius = 10, sectors = 16, rings = 8, divisions = 64, center = 0x444444, others = 0x888888) {
    const [points, paint] = [[], []];
    const both = [new Color(center), new Color(others)];
    const add = (i, ...ends) => {
      points.push(...ends);
      paint.push(...both[i % 2], ...both[i % 2]);
    };
    const at = (angle, r) => [Math.sin(angle) * r, 0, Math.cos(angle) * r];
    for (let i = 0; i < sectors; i++) add(i, 0, 0, 0, ...at((i / sectors) * Math.PI * 2, radius));
    for (let i = 0; i < rings; i++) {
      const r = radius - (radius / rings) * i;
      for (let k = 0; k < divisions; k++) add(i, ...at((k / divisions) * Math.PI * 2, r), ...at(((k + 1) / divisions) * Math.PI * 2, r));
    }
    super(linesOf(points, paint), material());
  }
}
export class AxesHelper extends LineSegments {
  constructor(size = 1) {
    super(linesOf(
      [0, 0, 0, size, 0, 0, 0, 0, 0, 0, size, 0, 0, 0, 0, 0, 0, size],
      [1, 0, 0, 1, 0.6, 0, 0, 1, 0, 0.6, 1, 0, 0, 0, 1, 0, 0.6, 1],
    ), material());
    this.type = "AxesHelper";
  }
}

const EDGES = [0, 1, 1, 3, 3, 2, 2, 0, 4, 5, 5, 7, 7, 6, 6, 4, 0, 4, 1, 5, 2, 6, 3, 7];
const edgesOf = (corners) => EDGES.flatMap((k) => [...corners[k]]);
const cornersOf = ({ min, max }) => [...Array(8).keys()].map((k) => [k & 1 ? max.x : min.x, k & 2 ? max.y : min.y, k & 4 ? max.z : min.z]);

/** Lines that are made anew when `update` is called. */
class Changing extends LineSegments {
  constructor(color) {
    super(new BufferGeometry(), material(color));
    this.matrixAutoUpdate = false;
  }
  _show(points) { this.geometry.setAttribute("position", new Float32BufferAttribute(points, 3)); }
  dispose() {}
}
export class BoxHelper extends Changing {
  constructor(object, color = 0xffff00) {
    super(color);
    this.object = object;
    this.update();
  }
  update() { this._show(edgesOf(cornersOf(new Box3().setFromObject(this.object)))); }
  setFromObject(object) {
    this.object = object;
    this.update();
    return this;
  }
}
export class Box3Helper extends Changing {
  constructor(box, color = 0xffff00) {
    super(color);
    this.box = box;
  }
  updateMatrixWorld(force) {
    if (!this.box.isEmpty()) this._show(edgesOf(cornersOf(this.box)));
    super.updateMatrixWorld(force);
  }
}
export class CameraHelper extends Changing {
  constructor(camera) {
    super(0xffaa00);
    this.camera = camera;
    this.update();
  }
  update() {
    this.camera.updateMatrixWorld();
    this.camera.updateProjectionMatrix();
    const box = { min: new Vector3(-1, -1, -1), max: new Vector3(1, 1, 1) };
    this._show(edgesOf(cornersOf(box).map((corner) => new Vector3(...corner).unproject(this.camera))));
  }
}
export class PlaneHelper extends Changing {
  constructor(plane, size = 1, color = 0xffff00) {
    super(color);
    Object.assign(this, { plane, size });
  }
  updateMatrixWorld(force) {
    const h = this.size / 2;
    const about = new Matrix4().lookAt(this.plane.normal, new Vector3(), Math.abs(this.plane.normal.y) > 0.99 ? new Vector3(1, 0, 0) : new Vector3(0, 1, 0));
    about.setPosition(this.plane.coplanarPoint(new Vector3()));
    const at = (x, y) => [...new Vector3(x, y, 0).applyMatrix4(about)];
    const [a, b, c, d] = [at(-h, -h), at(h, -h), at(h, h), at(-h, h)];
    this._show([a, b, b, c, c, d, d, a, a, c, b, d].flat());
    super.updateMatrixWorld(force);
  }
}
export class SkeletonHelper extends Changing {
  constructor(object) {
    super(0x00ff00);
    this.root = object;
    this.bones = [];
    object.traverse((one) => { if (one.isBone) this.bones.push(one); });
  }
  updateMatrixWorld(force) {
    const at = (bone) => [...new Vector3().setFromMatrixPosition(bone.matrixWorld)];
    this._show(this.bones.filter((bone) => bone.parent?.isBone).flatMap((bone) => [...at(bone), ...at(bone.parent)]));
    super.updateMatrixWorld(force);
  }
}
export class ArrowHelper extends Object3D {
  constructor(dir = new Vector3(0, 0, 1), origin = new Vector3(), length = 1, color = 0xffff00, headLength = length * 0.2, headWidth = headLength * 0.2) {
    super();
    this.type = "ArrowHelper";
    this.position.copy(origin);
    this.line = new Line(linesOf([0, 0, 0, 0, 1, 0]), new LineBasicMaterial({ color }));
    this.cone = new Mesh(new ConeGeometry(0.5, 1, 5, 1).translate(0, -0.5, 0), new MeshBasicMaterial({ color }));
    this.add(this.line, this.cone);
    this.setDirection(dir);
    this.setLength(length, headLength, headWidth);
  }
  setDirection(dir) { this.quaternion.setFromUnitVectors(new Vector3(0, 1, 0), dir); }
  setLength(length, headLength = length * 0.2, headWidth = headLength * 0.2) {
    this.line.scale.set(1, Math.max(0.0001, length - headLength), 1);
    this.cone.scale.set(headWidth, headLength, headWidth);
    this.cone.position.y = length;
  }
  setColor(color) {
    this.line.material.color.set(color);
    this.cone.material.color.set(color);
  }
  dispose() {}
}

/** Shows where a light is and where it shines. */
const lightHelper = (shapeOfLight) => class extends LineSegments {
  constructor(light, size = 1, color) {
    super(shapeOfLight(light, size), material(color ?? light.color));
    Object.assign(this, { light, color });
    this.matrixAutoUpdate = false;
    this.update();
  }
  update() {
    const { light } = this;
    light.updateWorldMatrix(true, false);
    const from = new Vector3().setFromMatrixPosition(light.matrixWorld);
    this.matrix.identity();
    if (light.target) {
      light.target.updateWorldMatrix(true, false);
      this.matrix.lookAt(new Vector3().setFromMatrixPosition(light.target.matrixWorld), from, new Vector3(0, 1, 0));
    }
    this.matrix.setPosition(from);
    this.matrixWorldNeedsUpdate = true;
    this.material.color.set(this.color ?? light.color);
  }
  dispose() {}
};
export const PointLightHelper = lightHelper((_, size) => new WireframeGeometry(new SphereGeometry(size, 4, 2)));
export const HemisphereLightHelper = lightHelper((_, size) => new WireframeGeometry(new OctahedronGeometry(size)));
export const DirectionalLightHelper = lightHelper((light, s) => {
  const far = light.position.distanceTo(light.target.position);
  return linesOf([-s, -s, 0, s, -s, 0, s, -s, 0, s, s, 0, s, s, 0, -s, s, 0, -s, s, 0, -s, -s, 0, 0, 0, 0, 0, 0, far]);
});
export const SpotLightHelper = lightHelper((light) => {
  const far = light.distance || light.position.distanceTo(light.target.position) || 10;
  const wide = far * Math.tan(light.angle);
  const at = (k) => [Math.cos((k / 16) * Math.PI) * wide, Math.sin((k / 16) * Math.PI) * wide, far];
  return linesOf([...Array(32).keys()].flatMap((k) => [...at(k), ...at(k + 1), ...(k % 8 ? [] : [0, 0, 0, ...at(k)])]));
});
