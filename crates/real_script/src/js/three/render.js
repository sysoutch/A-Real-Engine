// Sends what a scene of three.js shows to the engine, and afterwards only what
// changed. The numbers of the commands are also in `three.rs`.
import { Color, LinearSRGBColorSpace, Matrix4, NoColorSpace, Vector2, Vector3, Vector4 } from "./math.js";
import {
  AdditiveBlending, BackSide, DoubleSide, EquirectangularReflectionMapping, EquirectangularRefractionMapping,
  Mesh, MeshBasicMaterial, NearestFilter, NoToneMapping, Object3D, OrthographicCamera, PCFShadowMap, Scene, Texture,
  WebGLCoordinateSystem, WebGPUCoordinateSystem,
} from "./core.js";
import { copiesAsShape, hasOwnValues } from "./copies.js";
import { baking, WebGLRenderTarget } from "./loaders.js";
import { edges, PlaneGeometry } from "./shapes.js";
import { extrasOf, forgetPrograms, hasProgram, numbersOf, picturesFor, programOf, refreshFog, spread } from "./programs.js";
import { Canvas, colors, hint, page, shown } from "./page.js";

const { command, maths, pour, vec } = $engine;
const { window } = page.names;
const [MESH, IMAGE, PLACES, INSTANCES, LINES, POINTS, BONES, VISIBLE, SHEET, NUMBERS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const [FLAT, INSIDE_OUT, KEEPS_NORMALS] = [1, 2, 4];

/** Pictures after which what is not shown any more is forgotten. */
const FORGET_THINGS = 600;
const FORGET_REST = 3600;
// How many pictures it takes until what a page added is drawn and counted.
const PICTURES_UNTIL_COUNTED = 3;
// How often to look for a first picture. Games that nobody sees never have one.
const LOOKS_FOR_A_PICTURE = 120;
// How many milliseconds a picture spends at most on what `compile` left for it. Then the next one goes on.
const TIME_TO_PREPARE = 12;

colors.read = (name) => {
  const hex = Color.NAMES[name.toLowerCase()];
  return hex === undefined ? null : [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255];
};

const flat = (color, times = 1) => vec(color.r * times, color.g * times, color.b * times);

// ------------------------------------------------------- what the engine has

let ids = 0;
let round = 0;
/** Goes up when everything was forgotten, because another page began. */
let world = 0;
/** What was sent of each kind: number, and when it was last needed. */
let kept = { meshes: new Set(), images: new Set(), materials: new Set() };
/** Objects and what is shown for each of them. */
let records = new Map();
/** The same for objects that look different in one drawing than in others. */
let others = new Map();
/** What the page drew since the last picture. */
let drawn = null;
/** Whether something of the last drawing has to wait for its shader. */
let waiting = false;
/** What was drawn last, while something waits. Pages may not draw it again. */
let unfinished = null;
/** What it wants to have in its render targets. */
let shots = new Map();
/** Each drawing sees one layer of the engine. The first is the screen. */
let layers = new Map();
const SCREEN = 1;
const MOST_LAYERS = 32;
let boss = null;
/** The renderer whose planes cut what is sent. */
let cutter = null;
/** The fog of the scene that is looked at. */
let fog = null;
const MOST_CUTS = 4;
let last = new Map();

function* allRecords() {
  yield records;
  yield* others.values();
}

const SENT = Symbol("sent");
/** What is known about something of the page, if there is something. */
function knownOf(object) {
  const known = object[SENT];
  return known?.world === world ? known : undefined;
}

/** What is known about something of the page. Copies of it start anew. */
function sentOf(object, make) {
  const known = object[SENT];
  if (known?.world === world) return known;
  const value = make();
  value.world = world;
  Object.defineProperty(object, SENT, { value, writable: true, configurable: true });
  return value;
}

/** Something new in the engine, of one of the kinds above. */
function keep(kind, disposed) {
  const one = { id: ++ids, used: round, gone: false, disposed };
  kept[kind].add(one);
  return one;
}

function sweep() {
  for (const known of allRecords()) {
    for (const [object, record] of known) {
      if (round - record.seen < FORGET_THINGS) continue;
      forgetParts(record);
      if (known === records) object._quick = null;
      known.delete(object);
    }
  }
  for (const [key, known] of others) if (!known.size) others.delete(key);
  for (const [kind, all] of Object.entries(kept)) {
    const old = [...all].filter((one) => round - one.used > (one.disposed?.() ? 2 : one.stays ? Infinity : FORGET_REST));
    if (!old.length) continue;
    command(`forget ${kind}`, ...old.map((one) => one.id));
    for (const one of old) {
      one.gone = true;
      all.delete(one);
    }
  }
}

function forgetParts(record) {
  if (record.parts.length) command("forget things", ...record.parts.map((part) => part.id));
  record.parts = [];
}

// -------------------------------------------------------------------- shapes

const USED = ["position", "normal", "uv", "color", "skinIndex", "skinWeight"];

/** Whether a shape is still what it was when it was looked at last. */
function shapeOf(geometry) {
  const sent = knownOf(geometry) ?? sentOf(geometry, () => {
    geometry.addEventListener?.("dispose", () => { if (geometry[SENT]) geometry[SENT].disposed = true; });
    return { stamp: 0, seen: -1, was: [], variants: new Map(), disposed: false, more: new Set() };
  });
  if (sent.seen === round) return sent;
  sent.seen = round;
  sent.disposed = false;
  const { attributes, index, drawRange } = geometry;
  const { was } = sent;
  const version = index?.version, { start, count } = drawRange, { instanceCount } = geometry;
  let same = was[0] === index && was[1] === version && was[2] === start && was[3] === count && was[4] === instanceCount;
  if (!same) [was[0], was[1], was[2], was[3], was[4]] = [index, version, start, count, instanceCount];
  let at = 5;
  for (const names of sent.more.size ? [USED, sent.more] : [USED]) {
    for (const name of names) {
      const attribute = attributes[name], version = attribute?.version;
      if (was[at] !== attribute || was[at + 1] !== version) {
        was[at] = attribute;
        was[at + 1] = version;
        same = false;
      }
      at += 2;
    }
  }
  if (!same) sent.stamp++;
  return sent;
}

const none = new Float32Array(0);
/** All numbers of a part of a shape, as many for each point as wanted. */
function floats(attribute, size, fill = 0) {
  if (!attribute) return none;
  const { array, itemSize, count, normalized } = attribute;
  if (itemSize === size && !normalized) return array instanceof Float32Array ? array : Float32Array.from(array);
  const all = new Float32Array(count * size).fill(fill);
  spread(all, size, 0, attribute, size, count);
  return all;
}

function cornersOf(geometry, group) {
  const { index, attributes: { position }, drawRange } = geometry;
  const total = index ? index.count : position.count;
  const start = Math.max(drawRange.start, group?.start ?? 0);
  const end = Math.min(total, drawRange.start + drawRange.count, group ? group.start + group.count : Infinity);
  if (index) return Uint32Array.from(index.array.subarray(start, Math.max(start, end)));
  const all = new Uint32Array(Math.max(0, end - start));
  for (let i = 0; i < all.length; i++) all[i] = start + i;
  return all;
}

/** Colors from the ways a surface faces, for MeshNormalMaterial. */
function normalColors(geometry) {
  if (!geometry.attributes.normal) geometry.computeVertexNormals();
  const normal = geometry.attributes.normal;
  const all = new Float32Array(normal.count * 4);
  for (let i = 0; i < normal.count; i++) {
    for (let k = 0; k < 3; k++) all[i * 4 + k] = (normal.getComponent(i, k) * 0.5 + 0.5) ** 2.2;
    all[i * 4 + 3] = 1;
  }
  return all;
}

/** The mesh of the engine for a shape, or a part of it, used in one way. */
function meshOf(geometry, material, group, bones, program) {
  const shape = shapeOf(geometry);
  const flags = (material.flatShading ? FLAT : 0) | (material.side === BackSide ? INSIDE_OUT : 0) | (program ? KEEPS_NORMALS : 0);
  const colored = geometry.attributes.color && (material.vertexColors || (program && material.isShaderMaterial));
  const painted = material.isMeshNormalMaterial ? "normals" : colored ? "colors" : "";
  const more = program?.extras.length ? program.shape : "";
  const key = `${flags}/${painted}/${group ? `${group.start}-${group.count}` : ""}/${bones?.key ?? ""}/${more}`;
  let mesh = shape.variants.get(key);
  if (!mesh || mesh.gone) {
    mesh = keep("meshes", () => shape.disposed);
    shape.variants.set(key, mesh);
  }
  mesh.used = round;
  if (mesh.stamp === shape.stamp) return mesh;
  mesh.stamp = shape.stamp;
  const { position, normal, uv, skinIndex, skinWeight } = geometry.attributes;
  const copies = geometry.isInstancedBufferGeometry ? geometry._copies : undefined;
  const { color } = geometry.attributes;
  const differs = copies !== undefined && painted === "colors" && color.isInstancedBufferAttribute === true;
  const paint = painted === "normals" ? normalColors(geometry) : painted && !differs ? floats(color, 4, 1) : none;
  const lists = [
    copies === undefined ? Uint32Array.of(mesh.id, flags) : Uint32Array.of(mesh.id, flags, copies), floats(position, 3), floats(normal, 3), floats(uv, 2), paint, cornersOf(geometry, group),
  ];
  if (bones && skinIndex && skinWeight) {
    lists.push(Uint32Array.from(floats(skinIndex, 4)), floats(skinWeight, 4), bones.binds);
  }
  if (more) {
    while (lists.length < 9) lists.push(none);
    lists.push(extrasOf(program, geometry));
    for (const { name } of program.extras) shape.more.add(name);
  }
  if (copies !== undefined) {
    while (lists.length < 10) lists.push(none);
    lists.push(more ? extrasOf(program, geometry, copies) : none, differs ? floats(color, 4, 1).subarray(0, copies * 4) : none);
  }
  pour(MESH, lists);
  return mesh;
}

/** The lines of a shape as pairs of points, each time it changes. */
function linesOf(object, geometry, material, thing) {
  const shape = shapeOf(geometry);
  const painted = material.vertexColors && geometry.attributes.color;
  const key = `${shape.stamp}/${material.wireframe ? 1 : 0}/${painted ? 1 : 0}`;
  if (thing.lines === key) return;
  thing.lines = key;
  let points;
  let paint = none;
  if (object.isLine) {
    const pairs = object._pieces();
    const from = geometry.attributes.position;
    points = new Float32Array(pairs.length * 3);
    pairs.forEach((k, i) => points.set([from.getX(k), from.getY(k), from.getZ(k)], i * 3));
    if (painted) {
      paint = new Float32Array(pairs.length * 3);
      pairs.forEach((k, i) => paint.set([painted.getX(k), painted.getY(k), painted.getZ(k)], i * 3));
    }
  } else {
    if (shape.lines?.stamp !== shape.stamp) shape.lines = { stamp: shape.stamp, points: Float32Array.from(edges(geometry, 2)) };
    points = shape.lines.points;
  }
  pour(LINES, [Uint32Array.of(thing.id), points, paint]);
}

// -------------------------------------------------------------------- images

const half = (value) => {
  const [sign, power, rest] = [value & 0x8000 ? -1 : 1, (value >> 10) & 31, value & 1023];
  if (power === 0) return sign * 2 ** -14 * (rest / 1024);
  return power === 31 ? sign * 65504 : sign * 2 ** (power - 15) * (1 + rest / 1024);
};
const toScreen = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);

/** Four bytes for each pixel, whatever the page wrote. */
function pixelsOf({ data, width, height }, isColor, space) {
  const bytes = data.BYTES_PER_ELEMENT === 1;
  const light = isColor && space !== "srgb" && (!bytes || space === LinearSRGBColorSpace || space === NoColorSpace);
  const parts = Math.max(1, Math.round(data.length / (width * height)));
  if (bytes && !light && parts === 4) return new Uint8Array(data.buffer, data.byteOffset, data.length);
  const read = data instanceof Uint16Array ? (i) => half(data[i]) : bytes ? (i) => data[i] / 255 : (i) => data[i];
  const all = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    for (let k = 0; k < 4; k++) {
      const value = k === 3 ? (parts === 4 ? read(i * 4 + 3) : 1) : k < parts || parts < 3 ? read(i * parts + (parts < 3 ? 0 : k)) : 0;
      all[i * 4 + k] = (light && k < 3 ? toScreen(value) : value) * 255;
    }
  }
  return new Uint8Array(all.buffer);
}

/** The image that a render target draws into. */
function targetOf(target) {
  const sent = sentOf(target, () => {
    target.addEventListener("dispose", () => { if (target[SENT]) target[SENT].disposed = true; });
    return { entry: null, was: "", disposed: false };
  });
  sent.disposed = false;
  if (!sent.entry || sent.entry.gone) {
    sent.entry = keep("images", () => sent.disposed);
    sent.entry.stays = true;
    sent.was = "";
  }
  sent.entry.used = round;
  const about = {
    id: sent.entry.id, width: Math.max(1, Math.floor(target.width)), height: Math.max(1, Math.floor(target.height)),
    nearest: target.texture.magFilter === NearestFilter,
  };
  const now = Object.values(about).join();
  if (now !== sent.was) {
    sent.was = now;
    command("target", about);
  }
  return sent.entry.id;
}

/** What the image of a part of the screen is drawn into. */
function copyOf(texture) {
  const target = new WebGLRenderTarget(texture.image.width, texture.image.height);
  target.texture.magFilter = texture.magFilter;
  texture.addEventListener("dispose", () => target.dispose());
  return target;
}
/** A camera as it is now, for what is drawn after the page moved it on. Functions of the page may read all of it. */
function asItIs(camera) {
  const { position, quaternion, scale, matrix, matrixWorld, matrixWorldInverse, projectionMatrix, layers, zoom } = camera;
  const own = { zoom, _shown: { ...camera._shown }, parent: null, matrixAutoUpdate: false, matrixWorldAutoUpdate: false };
  for (const [name, value] of Object.entries({ position, quaternion, scale, matrix, matrixWorld, matrixWorldInverse, projectionMatrix })) own[name] = value.clone();
  own.layers = Object.assign(Object.create(Object.getPrototypeOf(layers)), layers);
  // Some of these cannot be written in cameras, but another object can have its own.
  return Object.create(camera, Object.fromEntries(Object.entries(own).map(([name, value]) => [name, { value, writable: true }])));
}

/** A function of the page that is called while something is drawn. If it fails, the rest is still drawn. */
function tellObject(object, name, geometry, view) {
  try {
    object[name](view.renderer, view.scene, view.camera, geometry, object.material, null);
  } catch (problem) {
    hint(`\`${name}\` of an object failed: ${problem?.message ?? problem}`);
  }
}

/** The same function of a whole scene, for each of its views. Pages choose there what this camera shows. */
function tellScene(scene, name, renderer, camera, target = null) {
  if (!hasOwnHook(scene, name)) return;
  try {
    scene[name](renderer, scene, camera, target);
  } catch (problem) {
    hint(`\`${name}\` of a scene failed: ${problem?.message ?? problem}`);
  }
}

/** The few things of WebGL itself that pages use beside three.js. */
function contextOf(renderer) {
  const [READ_FRAMEBUFFER, DRAW_FRAMEBUFFER, FRAMEBUFFER] = [0x8ca8, 0x8ca9, 0x8d40];
  const bound = { read: null, draw: null };
  return {
    READ_FRAMEBUFFER, DRAW_FRAMEBUFFER, FRAMEBUFFER, COLOR_BUFFER_BIT: 0x4000, DEPTH_BUFFER_BIT: 0x100, NEAREST: 0x2600, LINEAR: 0x2601,
    getExtension: () => null, getParameter: () => 0, isContextLost: () => false,
    bindFramebuffer(which, buffer) {
      if (which !== DRAW_FRAMEBUFFER) bound.read = buffer;
      if (which !== READ_FRAMEBUFFER) bound.draw = buffer;
    },
    /** Shaders that read a copy of the picture so far get what is behind their surface instead, so nothing is copied. */
    blitFramebuffer() {
      if (!bound.draw || bound.read !== renderer.getRenderTarget()) return hint("`blitFramebuffer` only copies what is being drawn into a render target");
      bound.draw.texture._behind = true;
    },
  };
}

/** A camera that sees a part of what another one sees, in pixels from the lower left. */
function partOf(camera, whole, { x, y, width, height }) {
  if (width === whole.x && height === whole.y) return camera;
  const part = camera.clone(false);
  // How far the middle of the part is from that of the whole, in halves of the whole.
  const [right, up] = [(x + width / 2) / (whole.x / 2) - 1, (y + height / 2) / (whole.y / 2) - 1];
  if (camera.isOrthographicCamera) {
    const [w, h] = [(camera.right - camera.left) / 2 / camera.zoom, (camera.top - camera.bottom) / 2 / camera.zoom];
    const [mx, my] = [(camera.right + camera.left) / 2 + right * w, (camera.top + camera.bottom) / 2 + up * h];
    const [pw, ph] = [(w * width) / whole.x, (h * height) / whole.y];
    Object.assign(part, { left: mx - pw, right: mx + pw, top: my + ph, bottom: my - ph, zoom: 1 });
  } else {
    Object.assign(part, { zoom: (camera.zoom * whole.y) / height, aspect: width / height });
  }
  part.updateProjectionMatrix();
  part.matrixAutoUpdate = part.matrixWorldAutoUpdate = false;
  part.matrixWorld.copy(camera.matrixWorld);
  part.matrixWorldInverse.copy(camera.matrixWorldInverse);
  return part;
}

/** Six images around one place, as one image of the whole sky. */
function skyOf(texture) {
  if (!texture.isCubeTexture) return imageOf(texture, true);
  const images = texture.image;
  if (images?.length !== 6 || images.some((image) => !image)) return undefined;
  const sent = sentOf(texture, () => ({ faces: [], entry: null, was: "" }));
  sent.faces = images.map((image, i) => {
    const known = sent.faces[i];
    if (known?.image === image) {
      if (sent.version !== texture.version) known.needsUpdate = true;
      return known;
    }
    const face = new Texture(image);
    face.flipY = false;
    face.colorSpace = texture.colorSpace;
    face.needsUpdate = true;
    return face;
  });
  sent.version = texture.version;
  const faces = sent.faces.map((face) => imageOf(face, true));
  if (faces.some((id) => id === undefined)) return undefined;
  if (!sent.entry || sent.entry.gone) {
    sent.entry = keep("images");
    sent.was = "";
  }
  sent.entry.used = round;
  const now = `${faces.join()}/${texture.version}`;
  if (now !== sent.was) {
    sent.was = now;
    const middle = command("cube", { id: sent.entry.id, faces });
    if (middle) texture._around = new Color(middle.x, middle.y, middle.z);
  }
  return sent.entry.id;
}

/** The number of an image, or none while its file is loading. */
function imageOf(texture, isColor) {
  if (!texture) return undefined;
  if (texture._target) return targetOf(texture._target);
  const { image } = texture;
  if (!image) return undefined;
  const sent = knownOf(texture) ?? sentOf(texture, () => {
    texture.addEventListener?.("dispose", () => { if (texture[SENT]) texture[SENT].disposed = true; });
    return { variants: new Map(), disposed: false };
  });
  sent.disposed = false;
  const nearest = texture.magFilter === NearestFilter;
  const key = (nearest ? 2 : 0) + (isColor ? 1 : 0);
  let known = sent.variants.get(key);
  if (!known || known.gone) {
    known = keep("images", () => sent.disposed);
    known.version = undefined;
    sent.variants.set(key, known);
  }
  known.used = round;
  if (image.file !== undefined && image.file !== null) {
    if (known.file !== image.file) {
      const about = command("image", { file: image.file, id: known.id, nearest });
      if (about.state === "ready") known.file = image.file;
    }
    return known.file ? known.id : undefined;
  }
  if (known.version !== texture.version && texture.version > 0) {
    const { width, height } = image;
    if (image._sheet && width && height) {
      known.version = texture.version;
      pour(SHEET, [Uint32Array.of(known.id, image._sheet(), nearest ? 1 : 0)]);
    } else if (image.data?.length && width && height) {
      known.version = texture.version;
      const pixels = pixelsOf(image, isColor, texture.isDataTexture ? texture.colorSpace : "srgb");
      pour(IMAGE, [Uint32Array.of(known.id, width, height, nearest ? 1 : 0), pixels]);
    }
  }
  return known.version === undefined ? undefined : known.id;
}

/** Whether the rows of an image count from the bottom, as `flipY` makes them. What is drawn
 * into a texture stands upright like the images of a page. */
const isFlipped = (texture) => Boolean(texture.flipY || texture._target);

/** How strong bumps are across and down. Green points to where the second number of a place
 * grows, which is down in an image that is not flipped. The engine takes it for up. */
const bumpsOf = (scale, laid) => [scale?.x ?? 1, (scale?.y ?? 1) * (laid && !isFlipped(laid) ? -1 : 1)];

/** How often an image repeats, where it begins, and how it is turned. */
function uvOf(texture) {
  if (!texture) return [1, 1, 0, 0, 0, 0];
  if (texture.matrixAutoUpdate) texture.updateMatrix();
  const e = texture.matrix.elements;
  if (isFlipped(texture)) return [e[0], -e[4], e[6], 1 - e[7], e[3], -e[1]];
  return [e[0], e[4], e[6], e[7], e[3], e[1]];
}

// ----------------------------------------------------------------- materials

const UNKNOWN = {
  bumpMap: "Use a `normalMap`",
  displacementMap: "Move the points of the shape instead",
  lightMap: "Multiply it into `map`",
};

/** Colors of shaders that pages write themselves, if one can be recognized. */
function colorOfShader(material) {
  const values = Object.values(material.uniforms ?? {}).map((uniform) => uniform?.value);
  return values.find((value) => value?.isColor) ?? new Color(0xcccccc);
}

/** The map of a material together with its `alphaMap`, as one image. */
function maskedOf(sent, map, mask) {
  const [color, holes] = [imageOf(map, true), imageOf(mask, false)];
  // A mask that is drawn by a camera cannot be read, and one that loads shows later.
  if (holes === undefined || mask._target || map?._target) return color;
  const key = `${color}:${map?.version}|${holes}:${mask.version}`;
  if (sent.masked?.key !== key || sent.masked.entry.gone) {
    const entry = sent.masked?.entry.gone === false ? sent.masked.entry : keep("images", () => sent.disposed);
    sent.masked = { key, entry };
    command("masked", { id: entry.id, color, mask: holes });
  }
  sent.masked.entry.used = round;
  return sent.masked.entry.id;
}

/** The planes that cut a material, four numbers for each. */
function cutsOf(material) {
  if (!cutter) return undefined;
  const own = cutter.localClippingEnabled ? material.clippingPlanes ?? [] : [];
  if (!cutter.clippingPlanes.length && !own.length) return undefined;
  const planes = [...cutter.clippingPlanes, ...own];
  if (!planes.length) return undefined;
  if (material.clipIntersection && own.length > 1) hint("`clipIntersection` has no effect: each plane cuts by itself");
  if (planes.length > MOST_CUTS) hint(`only ${MOST_CUTS} planes can cut a material`);
  return planes.slice(0, MOST_CUTS).flatMap(({ normal, constant }) => [normal.x, normal.y, normal.z, constant]);
}

const newState = () => ({ entry: null, seen: -1, was: "", disposed: false, others: null, whole: null });

const isLit = (m) => m.isMeshLambertMaterial || m.isMeshPhongMaterial || m.isMeshStandardMaterial;

/** What the renderer has of a material, for one object. Copies of one thing have
 * a shader of their own, and shadows only fall on what wants them. */
function stateOf(material, object) {
  const sent = knownOf(material) ?? sentOf(material, () => {
    material.addEventListener?.("dispose", () => {
      const known = material[SENT];
      if (!known) return;
      known.disposed = true;
      for (const one of Object.values(known.others ?? {})) one.disposed = true;
    });
    return newState();
  });
  const copies = object?.isInstancedMesh === true && hasProgram(material);
  const way = (copies ? (object.instanceColor === null ? 1 : 2) : 0) + (neverShaded(material, object) ? 3 : 0)
    + (object?.customDepthMaterial && hasProgram(material) ? 6 : 0);
  if (!way) return sent;
  sent.others ??= {};
  return (sent.others[way] ??= newState());
}

/** Whether no shadow falls on it, although there are some. */
const neverShaded = (material, object) => object?.isMesh === true && !object.receiveShadow
  && cutter?.shadowMap.enabled === true && (isLit(material) || material.isMeshToonMaterial === true);

/** What decides how a material looks, as one list. Its order does not matter. */
const TRAITS = [
  "flatShading", "vertexColors", "wireframe", "visible", "side", "blending", "transmission", "opacity", "transparent", "alphaTest",
  "alphaHash", "depthTest", "depthWrite", "forceSinglePass", "polygonOffset", "polygonOffsetFactor", "polygonOffsetUnits", "metalness",
  "roughness", "clearcoat", "clearcoatRoughness", "shininess", "emissiveIntensity", "clippingPlanes", "toneMapped",
  "stencilWrite", "stencilFunc", "stencilRef", "stencilFuncMask", "stencilWriteMask", "stencilFail", "stencilZFail", "stencilZPass",
];
const OPACITY = TRAITS.indexOf("opacity");
const MAPS = ["normalMap", "emissiveMap", "aoMap", "roughnessMap", "metalnessMap"];
/** Where the notes of a material have its color: behind its traits, shader, shadow material and whether it is shaded. */
const COLOR = TRAITS.length + 3;
const WHITE = new Color(1, 1, 1);

/** Makes a function that says whether these parts of something are what the list has of them from `at` on, and notes
 * them there. V8 is slow at looking up names from a list, so they are written out for it. */
function noterOf(names) {
  if (maths !== undefined) return (was, at, one) => maths.noted(was, at, one, names);
  const each = names.map((name, i) => `v = one[${JSON.stringify(name)}]; if (was[at + ${i}] !== v) { was[at + ${i}] = v; same = false; }`);
  return new Function("was", "at", "one", `let same = true, v; ${each.join("\n")} return same;`);
}
const noteTraits = noterOf(TRAITS);

/** Whether a material is what it was in the last picture. Most are, and to describe
 * one anew takes much longer. `sent.tinted` says whether its color or opacity is another one. */
function isMaterialAsBefore(sent, m, object, program) {
  sent.tinted = false;
  if (m.alphaMap || (m.isShaderMaterial && !program)) return false;
  const was = (sent.traits ??= []);
  const tint = (at, value) => {
    if (was[at] === value) return;
    was[at] = value;
    sent.tinted = true;
  };
  tint(OPACITY, m.opacity);
  tint(COLOR, m.color?.r);
  tint(COLOR + 1, m.color?.g);
  tint(COLOR + 2, m.color?.b);
  let at = TRAITS.length;
  let same = noteTraits(was, 0, m);
  const note = (value) => {
    if (was[at] !== value) {
      was[at] = value;
      same = false;
    }
    at++;
  };
  note(program);
  note(object?.customDepthMaterial);
  note(neverShaded(m, object));
  at += 3; // its color, see above
  note(m.emissive?.r);
  note(m.emissive?.g);
  note(m.emissive?.b);
  note(m.normalScale?.x);
  note(m.normalScale?.y);
  const map = m.map ?? m.matcap;
  note(imageOf(map, true));
  note(m.fog);
  for (let i = 0; i < MAPS.length; i++) {
    const own = m[MAPS[i]];
    note(own ? imageOf(own, MAPS[i] === "emissiveMap") : undefined);
  }
  const laid = map ?? m.normalMap ?? m.roughnessMap ?? m.emissiveMap ?? m.aoMap;
  if (laid) {
    if (laid.matrixAutoUpdate) laid.updateMatrix();
    const e = laid.matrix.elements;
    for (const k of [0, 1, 3, 4, 6, 7]) note(e[k]);
    note(laid.flipY);
  }
  if (cutter.clippingPlanes.length || (cutter.localClippingEnabled && m.clippingPlanes?.length)) {
    for (const value of cutsOf(m)) note(value);
  }
  if (program) for (const [name, texture] of picturesFor(sent)) {
    note(name);
    note(imageOf(texture, texture.colorSpace !== NoColorSpace));
  }
  note(at);
  if (sent.surface?.entry.gone) return false;
  if (sent.surface) sent.surface.entry.used = round;
  return same;
}

/** Everything else that a page can change in a material without a new version of it. */
const ALL = [
  ...TRAITS.filter((name) => name !== "opacity"), ...MAPS, "color", "emissive", "normalScale", "map", "matcap", "alphaMap", "onBeforeCompile", "version", "uniforms", "fog",
];
const RGB = ["r", "g", "b"];
const PLACE = [0, 1, 3, 4, 6, 7];
const LOOKS = ["flipY", "colorSpace", "magFilter", "isFramebufferTexture"];
const [noteEverything, noteColor, notePlace, noteLooks] = [ALL, RGB, PLACE, LOOKS].map(noterOf);
/** Where the numbers of a color begin that stand behind everything else. */
const [TINT, GLOW, BUMPS] = [ALL.length, ALL.length + 4, ALL.length + 7];
const LAID = BUMPS + 2;

/** Remembers how a material is, so that it can be told at once that it stayed so. */
function noteWhole(sent, m, program, spread, written) {
  if (m.alphaMap || (m.isShaderMaterial && !program) || cutsOf(m)) return;
  const map = m.map ?? m.matcap;
  const images = [[map, true]];
  for (const name of MAPS) images.push([m[name], name === "emissiveMap"]);
  const pictures = program ? picturesFor(sent) : [];
  for (const [, texture] of pictures) images.push([texture, texture.colorSpace !== NoColorSpace]);
  const shown = images.filter(([texture]) => texture);
  sent.whole = {
    was: new Array(LAID + PLACE.length + shown.length * LOOKS.length).fill(undefined),
    program, spread, written, fog: program ? fog : null,
    laid: map ?? m.normalMap ?? m.roughnessMap ?? m.emissiveMap ?? m.aoMap,
    pictures: program ? program.pictures.map((name) => ({ name, value: sent.uniforms[name]?.value })) : [],
    images: shown.map(([texture, isColor]) => ({ texture, isColor, id: imageOf(texture, isColor) })),
  };
  isWhole(sent, m);
}

/** Whether a material is in all as it was noted. `sent.tinted` says that its color or opacity is another one, which is
 * no difference unless it has a shader of the page. */
function isWhole(sent, m) {
  const { was, program, laid, images, pictures } = sent.whole;
  if (cutter.clippingPlanes.length || (cutter.localClippingEnabled && m.clippingPlanes?.length)) return false;
  if (sent.whole.fog !== (program ? fog : null)) return false;
  let same = noteEverything(was, 0, m);
  sent.tinted = m.color ? !noteColor(was, TINT, m.color) : false;
  if (was[TINT + 3] !== m.opacity) {
    was[TINT + 3] = m.opacity;
    sent.tinted = true;
  }
  if (sent.tinted && program) same = false;
  if (m.emissive) same = noteColor(was, GLOW, m.emissive) && same;
  if (m.normalMap && m.normalScale && (was[BUMPS] !== m.normalScale.x || was[BUMPS + 1] !== m.normalScale.y)) {
    [was[BUMPS], was[BUMPS + 1]] = [m.normalScale.x, m.normalScale.y];
    same = false;
  }
  let at = LAID;
  if (laid) {
    if (laid.matrixAutoUpdate) laid.updateMatrix();
    same = notePlace(was, at, laid.matrix.elements) && same;
    at += PLACE.length;
  }
  for (let i = 0; i < images.length; i++) {
    const { texture, isColor, id } = images[i];
    same = noteLooks(was, at, texture) && same;
    at += LOOKS.length;
    if (imageOf(texture, isColor) !== id) same = false;
  }
  for (let i = 0; i < pictures.length; i++) {
    if (sent.uniforms[pictures[i].name]?.value !== pictures[i].value) same = false;
  }
  if (sent.surface) {
    if (sent.surface.entry.gone) return false;
    sent.surface.entry.used = round;
  }
  return same;
}

/** `waits` says that it may come with a later picture. Then its entry is `late`. So it is with `ahead` until a thread
 * has translated its shader. */
function materialOf(material, object, waits, ahead) {
  const sent = stateOf(material, object);
  const written = hasProgram(material) && !object?.isPoints;
  if (object?.isPoints && material.isShaderMaterial) hint("points cannot have a shader of the page yet, so they get a plain color");
  const instanced = object?.isInstancedMesh === true;
  const tinted = instanced && object.instanceColor !== null;
  const spread = instanced && hasOwnValues(object);
  sent.disposed = false;
  if (sent.entry && !sent.entry.gone) {
    sent.entry.used = round;
    if (sent.seen === round) return sent.entry;
  } else {
    sent.entry = keep("materials", () => sent.disposed);
    // The engine forgot it, so whatever was noted about it has to be sent once more.
    sent.was = "";
    sent.whole = sent.numbers = null;
  }
  sent.seen = round;
  const m = material;
  const { whole } = sent;
  // The other notes of a material do not know what these ones saw fade.
  let faded = false;
  if (whole) {
    sent.tinted = true;
    if (sent.whole.spread === spread && sent.whole.written === written && isWhole(sent, m)) {
      if (sent.whole.program) {
        if (fog && m.isShaderMaterial && m.fog) refreshFog(sent.uniforms, fog);
        sendNumbers(sent, sent.whole.program);
      } else if (sent.tinted) sendTint(sent, m);
      return sent.entry;
    }
    sent.whole = null;
    faded = sent.tinted;
  }
  // Whatever decides which mesh it needs, and whether it is shown at all.
  sent.entry.ways = (m.flatShading ? 1 : 0) | (m.vertexColors ? 2 : 0) | (m.wireframe ? 4 : 0) | (m.visible === false ? 8 : 0) | (m.side << 4);
  const lit = isLit(m);
  let [metal, rough] = [0, 1];
  if (m.isMeshStandardMaterial) {
    [metal, rough] = [m.metalness, m.roughness];
    if (m.clearcoat > 0) rough += (m.clearcoatRoughness - rough) * 0.6 * m.clearcoat;
  } else if (m.isMeshPhongMaterial) {
    rough = (2 / (Math.max(m.shininess, 0) + 2)) ** 0.25;
  }
  const cuts = cutsOf(m);
  let program = null;
  if (written) {
    if (!lit && !m.isMeshBasicMaterial && !m.isShaderMaterial) hint(`${m.type}: \`onBeforeCompile\` has no effect for this kind`);
    else program = programOf(sent, m, { renderer: cutter, instanced, spread, tinted, cuts: (cuts?.length ?? 0) / 4, fog, rough, metal, nextId: () => ++ids, round, waits, ahead });
  }
  sent.entry.late = program === undefined;
  if (sent.entry.late) {
    waiting = true;
    return sent.entry;
  }
  sent.entry.program = program;
  if (sent.was && isMaterialAsBefore(sent, m, object, program)) {
    // The shaders of pages have both among their numbers.
    if ((sent.tinted || faded) && !program) sendTint(sent, m);
    sendNumbers(sent, program);
    // What was noted is up to date, unless it stopped at one of these.
    const isNoted = whole && !cuts && !program && !whole.program && whole.spread === spread && whole.written === written;
    if (isNoted) sent.whole = whole;
    else noteWhole(sent, m, program, spread, written);
    return sent.entry;
  }
  let color = m.isShaderMaterial ? colorOfShader(m) : m.isMeshNormalMaterial ? new Color(1, 1, 1) : m.color ?? new Color(1, 1, 1);
  const glows = m.blending === AdditiveBlending;
  const clear = isClear(m);
  for (const name in UNKNOWN) if (m[name]) hint(`\`${name}\` of materials is not shown. ${UNKNOWN[name]}`);

  const map = m.map ?? m.matcap;
  const laid = map ?? m.alphaMap ?? m.normalMap ?? m.roughnessMap ?? m.emissiveMap ?? m.aoMap;
  const fields = {
    kind: lit ? "lit" : m.isMeshToonMaterial ? "toon" : "plain",
    opacity: opacityOf(m),
    metal,
    rough,
    map: m.alphaMap ? maskedOf(sent, map, m.alphaMap) : imageOf(map, true),
    bump_scale: bumpsOf(m.normalScale, laid),
    toned: !lit && m.toneMapped !== false,
    both_sides: m.side === DoubleSide,
    holes: m.alphaTest > 0 ? m.alphaTest : m.alphaHash ? 0.5 : 0,
    blend: m.transparent || glows || clear,
    adds: glows,
    no_fog: m.fog === false,
    on_top: m.depthTest === false,
    // What a shader does shows in a shadow only if the page asks for that.
    plain_shadow: written && !object?.customDepthMaterial && !(m.alphaTest > 0) && !cuts?.length,
    // three.js draws the back of these first, and then the front. Here both come at once.
    no_shadows: neverShaded(m, object),
    covers: m.depthWrite && (m.side !== DoubleSide || m.forceSinglePass === true),
    cuts,
    offset: m.polygonOffset ? [m.polygonOffsetFactor, m.polygonOffsetUnits] : undefined,
    stencil: m.stencilWrite
      ? [m.stencilFunc, m.stencilRef, m.stencilFuncMask, m.stencilWriteMask, m.stencilFail, m.stencilZFail, m.stencilZPass] : undefined,
    uv: uvOf(laid),
  };
  let glow = null;
  if (lit || m.isMeshToonMaterial) {
    fields.bumps = imageOf(m.normalMap, false);
    fields.glow_map = imageOf(m.emissiveMap, true);
    glow = m.emissive;
    const own = [m.aoMap, m.roughnessMap, m.metalnessMap].map((texture) => imageOf(texture, false));
    if (own.some((id) => id !== undefined)) {
      const key = own.join();
      if (sent.surface?.key !== key || sent.surface.entry.gone) {
        sent.surface = { key, entry: keep("images", () => sent.disposed) };
        const [shading, rough, metal] = own;
        command("surface", { id: sent.surface.entry.id, shading, rough, metal });
      }
      sent.surface.entry.used = round;
      fields.surface = sent.surface.entry.id;
    }
  }
  if (program) {
    // Its colors are among its numbers.
    const pictures = picturesFor(sent).map(([name, texture]) => [name, imageOf(texture, texture.colorSpace !== NoColorSpace)]);
    const known = pictures.filter(([, id]) => id !== undefined);
    Object.assign(fields, {
      program: program.id, opacity: 1, metal: 0, rough: 1, holes: 0, blend: m.transparent || glows || clear,
      picture_names: known.map(([name]) => name), picture_ids: known.map(([, id]) => id),
    });
    color = new Color(1, 1, 1);
    glow = null;
  }
  const strength = glow ? m.emissiveIntensity : 0;
  const now = `${Object.values(fields).join()}|${color.r},${color.g},${color.b}|${strength ? `${glow.r * strength},${glow.g * strength},${glow.b * strength}` : ""}`;
  if (now !== sent.was) {
    sent.was = now;
    command("material", { id: sent.entry.id, color: flat(color), glow: strength ? flat(glow, strength) : vec(), ...fields });
  }
  sendNumbers(sent, program);
  return sent.entry;
}

const isClear = (m) => m.transmission > 0;
const opacityOf = (m) => (isClear(m) ? m.opacity * (1 - m.transmission * 0.8) : m.transparent ? m.opacity : 1);

/** Only its color and opacity. Many things fade in and out, and all of a material takes much longer. */
function sendTint(sent, m) {
  const { r, g, b } = m.color ?? WHITE;
  command("tint", sent.entry.id, r, g, b, opacityOf(m));
  // It is not what was described any more, whatever comes next.
  sent.was = "only tinted";
}

/** What a page wrote into the uniforms of its shader. */
function sendNumbers(sent, program) {
  const numbers = program?.slots ? numbersOf(sent) : null;
  if (numbers) pour(NUMBERS, [Uint32Array.of(sent.entry.id), numbers]);
}

// ------------------------------------------------------------------- objects

const seenFrom = new Matrix4();
const turned = new Matrix4();
const point = new Vector3();
/** Where the middle of what a sun shades lies, as high as what it looks at. Pages let this area follow their
 * camera, with a sun that stays where it is. */
function middleOfShadows({ left, right, top, bottom }, matrix, from, to) {
  const aside = new Vector3((left + right) / 2, (top + bottom) / 2, 0).applyMatrix4(matrix).sub(from);
  const down = to.y - from.y;
  return aside.addScaledVector(point.subVectors(to, from), down ? -aside.y / down : 0).add(to);
}
/** Where things are that moved, as lists with room for more. */
const places = { count: 0, ids: new Uint32Array(256), matrices: new Float32Array(256 * 16) };
const flags = { ids: [], values: [] };

/** Bones of a character, with where each began. */
function bonesOf(object, record) {
  const { skeleton, bindMatrix } = object;
  if (!skeleton) return null;
  if (record.bones?.skeleton === skeleton) return record.bones;
  const { bones, boneInverses } = skeleton;
  const binds = new Float32Array(bones.length * 16);
  boneInverses.forEach((inverse, i) => new Matrix4().multiplyMatrices(inverse, bindMatrix).toArray(binds, i * 16));
  // Characters of the same kind share a mesh.
  let number = 7;
  for (const value of binds) number = (Math.imul(number, 31) + Math.round(value * 4096)) | 0;
  return (record.bones = { skeleton, binds, key: `${bones.length}:${number}` });
}

function partsOf(object, view) {
  const { geometry } = object;
  const material = view.over && object.isMesh ? view.over : object.material;
  if (!Array.isArray(material)) return material ? [{ material, group: null }] : [];
  return geometry.groups.map((group) => ({ material: material[group.materialIndex], group })).filter((part) => part.material);
}

const hasOwnHook = (object, name) => object[name] !== Object3D.prototype[name];

const ONLY_SHADOW = "only";

/** Whether it casts a shadow, or is nothing but one. */
const shadesOf = (object, view) => (view.onlyShadows ? ONLY_SHADOW : object.castShadow && view.shadows);

/** Most things are what they were a moment ago, and at most somewhere else. */
function isAsBefore(object, geometry, quick, view) {
  const { material } = object;
  if (quick.material !== material || quick.geometry !== geometry || view.over) return false;
  if (quick.renderOrder !== object.renderOrder || quick.frustumCulled !== object.frustumCulled) return false;
  if (quick.shades !== shadesOf(object, view)) return false;
  const { entry, mesh } = quick;
  if (entry.gone || mesh.gone) return false;
  // Many share a material and a shape, which are looked at once.
  const sent = stateOf(material, object);
  if (sent.seen !== round) materialOf(material, object, view.stays);
  if (sent.entry !== entry || entry.late || entry.ways !== quick.ways) return false;
  if (geometry[SENT]?.seen !== round) shapeOf(geometry);
  if (geometry[SENT].stamp !== mesh.stamp) return false;
  if (quick.copied && entry.program && hasOwnValues(object)) return false;
  mesh.used = round;
  return true;
}

function placeAt(id, { elements }) {
  const at = places.count++;
  if (at === places.ids.length) {
    const { ids, matrices } = places;
    places.ids = new Uint32Array(at * 2);
    places.ids.set(ids);
    places.matrices = new Float32Array(at * 32);
    places.matrices.set(matrices);
  }
  places.ids[at] = id;
  places.matrices.set(elements, at * 16);
}

/** Things can look different in one drawing: made of one material, or turned to
 * its camera. */
function recordsFor(object, view) {
  const own = object.isMesh ? view.over : object.isSprite && view.layer !== SCREEN ? view.key : null;
  if (!own) return records;
  let known = others.get(own);
  if (!known) others.set(own, (known = new Map()));
  return known;
}

/** Notes which drawings show it. */
function mark(record, view) {
  record.seen = round;
  if (view.stays) {
    if (record.stayed !== round) record.base = 0;
    record.stayed = round;
    record.base |= view.layer;
  } else {
    if (record.shot !== round) record.extra = 0;
    record.shot = round;
    record.extra |= view.layer;
  }
}

/** Where a sprite is, turned to the camera of a drawing. */
function facing(sprite, { camera }) {
  const matrix = sprite._facing(camera, seenFrom);
  if (sprite.material.sizeAttenuation === false && camera.isPerspectiveCamera) {
    point.setFromMatrixPosition(matrix).applyMatrix4(camera.matrixWorldInverse);
    const e = matrix.elements;
    for (let i = 0; i < 12; i++) e[i] *= -point.z;
  }
  return matrix;
}

function showObject(object, view) {
  const { geometry } = object;
  if (!geometry?.attributes?.position) return;
  const known = recordsFor(object, view);
  let record = known.get(object);
  const quick = record?.quick;
  // What it does may change anything, so it comes first.
  if (hasOwnHook(object, "onBeforeRender")) tellObject(object, "onBeforeRender", geometry, view);
  if (quick && isAsBefore(object, geometry, quick, view)) {
    mark(record, view);
    // Its look is still the right one with other shadows, so the engine can go on alone.
    quick.shadowed = view.shadows;
    if (object.isSprite) {
      // The camera moves, even if the sprite does not.
      record.moves = object._moves;
      placeAt(quick.id, facing(object, view));
    } else if (record.moves !== object._moves || !object.matrixWorldAutoUpdate) {
      record.moves = object._moves;
      placeAt(quick.id, object.matrixWorld);
    }
    if (quick.copied) copiesOf(object, record.parts[0]);
    view.info.calls++;
    view.info.triangles += quick.copied ? quick.triangles * object.count : quick.triangles;
    if (hasOwnHook(object, "onAfterRender")) tellObject(object, "onAfterRender", geometry, view);
    return;
  }
  if (!record) {
    record = { parts: [], seen: 0, stayed: 0, shot: 0, base: 0, extra: 0, layers: SCREEN, changed: true, moves: -1, bones: null };
    known.set(object, record);
  }
  mark(record, view);
  const bones = object.isSkinnedMesh ? bonesOf(object, record) : null;
  const wanted = partsOf(object, view);
  if (wanted.length < record.parts.length) {
    command("forget things", ...record.parts.splice(wanted.length).map((part) => part.id));
  }
  // Some objects always look at the camera, others are placed by the page.
  let { matrixWorld } = object;
  let moved = record.moves !== object._moves || !object.matrixWorldAutoUpdate;
  record.moves = object._moves;
  if (object.isSprite) {
    matrixWorld = facing(object, view);
    moved = true;
  }

  wanted.forEach(({ material, group }, at) => {
    let part = record.parts[at];
    if (!part) {
      record.parts[at] = part = { id: ++ids, was: "", lines: "", hidden: false, layers: SCREEN };
      record.changed = true;
      moved = true;
    }
    const isLine = object.isLine || (object.isMesh && material.wireframe);
    const kind = isLine ? "lines" : object.isPoints ? "points" : "mesh";
    const entry = isLine ? null : materialOf(material, object, view.stays);
    if (entry?.late) {
      // It stays as it was, or comes with one of the next pictures.
      record.quick = null;
      if (part.was && moved) placeAt(part.id, matrixWorld);
      return;
    }
    // One shape of all copies, if the shader reads more of each than its place.
    const spread = kind === "mesh" && entry.program && hasOwnValues(object);
    const instanced = object.isInstancedMesh === true && !spread;
    const mesh = kind === "mesh" ? meshOf(spread ? copiesAsShape(object) : geometry, material, group, bones, entry.program) : null;
    const { color = new Color(1, 1, 1) } = material;
    const own = isLine ? `${color.r},${color.g},${color.b},${material.transparent ? material.opacity : 1}` : "";
    const size = object.isPoints ? `${material.size}${material.sizeAttenuation}` : "";
    const casts = shadesOf(object, view);
    const now = `${kind}/${mesh?.id}/${entry?.id}/${bones?.key}/${own}/${size}/${casts}/${object.renderOrder}/${object.frustumCulled}`;
    if (now !== part.was) {
      if (part.was && part.was.split("/")[0] !== kind) {
        command("forget things", part.id);
        part.layers = SCREEN;
        record.changed = true;
      }
      // Which drawings show it was not sent while it had to wait.
      if (!part.was) record.changed = true;
      part.was = now;
      command("thing", {
        id: part.id, kind, mesh: mesh?.id, material: entry?.id, bones: bones ? bones.skeleton.bones.length : 0,
        instanced, matrix: matrixWorld.elements,
        color: isLine ? flat(color) : vec(1, 1, 1), opacity: isLine && material.transparent ? material.opacity : 1,
        size: material.size, shrinks: material.sizeAttenuation !== false, shades: casts !== false, unseen: casts === ONLY_SHADOW,
        always: spread || object.frustumCulled === false,
        order: object.renderOrder, turn: object.id,
      });
      part.poses = undefined;
    }
    if (isLine) linesOf(object, geometry, material, part);
    if (object.isPoints) pointsOf(geometry, material, part);
    if (moved) {
      placeAt(part.id, matrixWorld);
    }
    if (instanced) copiesOf(object, part);
    if (bones) poseOf(bones.skeleton, part);
    const visible = material.visible !== false;
    if (part.hidden === visible) {
      part.hidden = !visible;
      record.changed = true;
    }
    view.info.calls++;
    const copied = object.isInstancedMesh === true;
    const triangles = kind === "mesh" ? ((geometry.index ?? geometry.attributes.position).count / 3) * (geometry._copies ?? 1) : 0;
    view.info.triangles += copied && geometry._copies === undefined ? triangles * object.count : triangles;
    const isAlone = kind === "mesh" && !group && !bones && !spread && !view.over;
    record.quick = isAlone && !(copied && geometry._copies !== undefined) ? {
      copied,
      id: part.id, geometry, material, entry, mesh, ways: entry.ways, shades: casts, renderOrder: object.renderOrder, frustumCulled: object.frustumCulled, triangles,
      // For the engine, see `Still` in `maths.rs`.
      onBeforeRender: object.onBeforeRender, onAfterRender: object.onAfterRender,
      receiveShadow: object.receiveShadow, shadowed: view.shadows, look: stateOf(material, object), shape: geometry[SENT], record,
    } : null;
  });
  // The engine itself only looks at things without anything special.
  const isPlain = !object.isInstancedMesh && !hasOwnHook(object, "onBeforeRender") && !hasOwnHook(object, "onAfterRender");
  if (known === records && object.isMesh) object._quick = isPlain ? record.quick : null;
  if (hasOwnHook(object, "onAfterRender")) {
    tellObject(object, "onAfterRender", geometry, view);
  }
}

function pointsOf(geometry, material, part) {
  const shape = shapeOf(geometry);
  const { position, color } = geometry.attributes;
  const key = `${shape.stamp}/${material.vertexColors}`;
  if (part.lines === key) return;
  part.lines = key;
  const { start, count } = geometry.drawRange;
  const cut = (all) => all.subarray(start * 3, Math.min(all.length, (start + count) * 3));
  pour(POINTS, [Uint32Array.of(part.id), cut(floats(position, 3)), material.vertexColors && color ? cut(floats(color, 3)) : none]);
}

function copiesOf(object, part) {
  const { instanceMatrix, instanceColor, count } = object;
  const was = (part.copies ??= {}), version = instanceMatrix.version, tint = instanceColor?.version;
  if (was.instanceMatrix === instanceMatrix && was.version === version && was.instanceColor === instanceColor && was.tint === tint && was.count === count) return;
  Object.assign(was, { instanceMatrix, version, instanceColor, tint, count });
  const most = Math.min(count, instanceMatrix.count);
  const tints = instanceColor ? instanceColor.array.subarray(0, most * 3) : none;
  pour(INSTANCES, [Uint32Array.of(part.id), instanceMatrix.array.subarray(0, most * 16), tints]);
}

function poseOf(skeleton, part) {
  const { bones } = skeleton;
  let moves = 0;
  for (const bone of bones) moves += bone._moves;
  if (part.poses === moves) return;
  part.poses = moves;
  const all = (skeleton._poured ??= new Float32Array(bones.length * 16));
  bones.forEach((bone, i) => all.set(bone.matrixWorld.elements, i * 16));
  pour(BONES, [Uint32Array.of(part.id), all]);
}

// ----------------------------------------------------------- lights and scene

const [from, to] = [new Vector3(), new Vector3()];

/** What was sent for a drawing. */
function lastOf(layer) {
  if (!last.has(layer)) last.set(layer, { lights: "", scene: "" });
  return last.get(layer);
}

function lightsOf(lights, view) {
  const [above, below] = [new Color(0, 0, 0), new Color(0, 0, 0)];
  const all = [];
  let sun = null;
  const suns = lights.filter((light) => light.isDirectionalLight && light.intensity > 0);
  const main = suns.find((light) => light.castShadow) ?? suns.toSorted((a, b) => b.intensity - a.intensity)[0];
  for (const light of lights) {
    const { color, intensity } = light;
    if (light.isAmbientLight || light.isHemisphereLight || light.isLightProbe) {
      const share = intensity / Math.PI;
      above.add(new Color().copy(color).multiplyScalar(share));
      below.add(new Color().copy(light.groundColor ?? color).multiplyScalar(share));
      continue;
    }
    if (intensity <= 0) continue;
    from.setFromMatrixPosition(light.matrixWorld);
    const matrix = new Matrix4();
    if (light.target) {
      to.setFromMatrixPosition(light.target.matrixWorld);
      matrix.lookAt(from, to, Object3D.DEFAULT_UP);
    }
    matrix.setPosition(from);
    if (light.isDirectionalLight) {
      if (light !== main) {
        // The engine has one sun. Others become light from their side.
        hint("only one DirectionalLight casts light from a direction. The others light everything a little");
        const height = from.clone().sub(to).normalize().y;
        above.add(new Color().copy(color).multiplyScalar((intensity / Math.PI) * Math.max(0.15, height) * 0.7));
        below.add(new Color().copy(color).multiplyScalar((intensity / Math.PI) * Math.max(0.15, -height) * 0.7));
        continue;
      }
      const { camera } = light.shadow;
      sun = { far: Math.max(Math.abs(camera.right - camera.left), Math.abs(camera.top - camera.bottom)), middle: middleOfShadows(camera, matrix, from, to) };
      all.push({ kind: "sun", matrix, color, strength: intensity, shadows: view.shadows && light.castShadow });
      continue;
    }
    const strength = light.isRectAreaLight ? (intensity * light.width * light.height) / 2 : intensity;
    const range = light.distance > 0 ? light.distance : Math.min(200, Math.max(4, Math.sqrt(strength * 100)));
    const one = { kind: light.isSpotLight ? "spot" : "point", matrix, color, strength, shadows: false, range };
    if (light.isSpotLight) Object.assign(one, { angle: light.angle, softness: light.penumbra });
    all.push(one);
  }
  const now = all.map((one) => Object.values(one).map((v) => (v.isColor ? v.toArray() : v.elements ?? v)).join()).join("|");
  const was = lastOf(view.layer);
  if (now !== was.lights) {
    was.lights = now;
    command("lights", view.layer, ...all.map((one) => ({ ...one, matrix: one.matrix.elements, color: flat(one.color) })));
  }
  return { above, below, sun };
}

const isPanorama = (texture) => texture?.isTexture
  && [EquirectangularReflectionMapping, EquirectangularRefractionMapping].includes(texture.mapping);

/** A flat picture behind everything, as large as the view. */
function showBackdrop(texture, view) {
  const known = sentOf(view.camera, () => ({ meshes: new Map() })).meshes;
  if (!known.has(texture)) {
    const material = new MeshBasicMaterial({ map: texture, fog: false });
    const mesh = new Mesh(new PlaneGeometry(2, 2), material);
    mesh.matrixWorldAutoUpdate = false;
    known.set(texture, mesh);
  }
  const mesh = known.get(texture);
  const { camera } = view;
  const shot = camera._shown ?? {};
  const far = (shot.far ?? 2000) * 0.98;
  const high = camera.isOrthographicCamera ? shot.height / 2 : (far * Math.tan(((shot.fov ?? 50) * Math.PI) / 360)) / (shot.zoom ?? 1);
  mesh.matrixWorld.makeScale(high * (shot.aspect ?? view.aspect), high, 1).setPosition(shot.x ?? 0, shot.y ?? 0, -far).premultiply(camera.matrixWorld);
  showObject(mesh, view);
}

const [BOTH_SIDES, LIT, PAINTED] = [1, 2, 4];
const numbersIn = (color, times = 1) => [color.r * times, color.g * times, color.b * times];

/** A light as `mirror.rs` takes it: kind, color, color from below, where it is or comes from, reach, decay. */
function lampOf(light) {
  const { color, intensity } = light;
  const place = new Vector3().setFromMatrixPosition(light.matrixWorld);
  if (light.isAmbientLight) return [0, ...numbersIn(color, intensity), 0, 0, 0, 0, 1, 0, 0, 0];
  if (light.isHemisphereLight) return [1, ...numbersIn(color, intensity), ...numbersIn(light.groundColor, intensity), 0, 1, 0, 0, 0];
  if (light.isDirectionalLight) {
    light.target.updateWorldMatrix(true, false);
    place.sub(new Vector3().setFromMatrixPosition(light.target.matrixWorld)).normalize();
    return [2, ...numbersIn(color, intensity), 0, 0, 0, ...place.toArray(), 0, 0];
  }
  if (light.isPointLight || light.isSpotLight) return [3, ...numbersIn(color, intensity), 0, 0, 0, ...place.toArray(), light.distance, light.decay];
  return [];
}

const lightIn = ({ above, middle, below }) => {
  const color = ({ x, y, z }) => new Color(x, y, z);
  return { above: color(above), middle: color(middle), below: color(below) };
};

/** What a small scene shows all around, for things that mirror it. Without an answer it is too large. */
baking.scene = (scene, from) => {
  if (scene._around) return null;
  scene.updateMatrixWorld(true);
  const [things, lamps] = [[], []];
  scene.traverseVisible((object) => {
    if (object.isLight) lamps.push(...lampOf(object));
    if (!object.isMesh || !object.geometry?.attributes.position) return;
    const all = Array.isArray(object.material);
    const groups = all ? object.geometry.groups.map((group) => [object.material[group.materialIndex], group]) : [[object.material]];
    for (const [material, group] of groups) {
      if (!material?.visible) continue;
      const image = imageOf(material.map, true);
      const color = material.color ?? new Color(1, 1, 1);
      const glow = material.emissive ? numbersIn(material.emissive, material.emissiveIntensity ?? 1) : [0, 0, 0];
      const flags = (material.side === DoubleSide ? BOTH_SIDES : 0) | (isLit(material) ? LIT : 0) | (material.vertexColors ? PAINTED : 0);
      const thing = [meshOf(object.geometry, material, group).id, image ?? -1, flags, ...numbersIn(color), ...glow, ...uvOf(material.map)];
      const count = object.isInstancedMesh ? object.count : 1;
      for (let i = 0; i < count; i++) {
        const matrix = object.matrixWorld.clone();
        if (object.isInstancedMesh) matrix.multiply(new Matrix4().fromArray(object.instanceMatrix.array, i * 16));
        things.push(...thing, ...matrix.elements);
      }
    }
  });
  const entry = keep("images");
  const behind = scene.background?.isColor ? scene.background : new Color(0, 0, 0);
  const light = command("mirror", { id: entry.id, things, lamps, behind: flat(behind), from: vec(from?.x ?? 0, from?.y ?? 0, from?.z ?? 0) });
  return light ? { ...lightIn(light), entry, world } : null;
};

/** The image that smooth things mirror, made once from what a page baked or from an image around everything. */
function mirrorOf(environment) {
  const baked = environment._baked;
  if (baked) {
    if (baked.world !== world || baked.entry.gone) return undefined;
    baked.entry.used = round;
    return baked.entry.id;
  }
  if (!environment.isCubeTexture && !isPanorama(environment)) return undefined;
  const image = skyOf(environment);
  if (image === undefined) return undefined;
  const key = `${world}/${image}/${environment.version}`;
  let known = environment._mirror;
  if (known?.key !== key || known.entry.gone) {
    const entry = known?.world === world && !known.entry.gone ? known.entry : keep("images");
    const light = command("mirror", { id: entry.id, image, cube: environment.isCubeTexture === true });
    known = environment._mirror = { key, entry, world, ...(light ? lightIn(light) : {}) };
  }
  known.entry.used = round;
  return known.above ? known.entry.id : undefined;
}

/** The colors that surroundings have, and the light that comes from there. */
function ringsOf(environment, strength) {
  const times = (color, by) => new Color().copy(color).multiplyScalar(by * strength);
  const baked = environment._baked ?? environment._mirror;
  if (baked?.above) {
    const { above, middle, below } = baked;
    return { above: times(above, 1), middle: times(middle, 1), below: times(below, 1), fromAbove: times(above, 1), fromBelow: times(below, 1) };
  }
  const known = environment._rings;
  if (known) {
    const both = (a, b) => times(a, 0.65).add(times(b, 0.35));
    return {
      above: times(known.above, 1), middle: times(known.middle, 1), below: times(known.below, 1),
      fromAbove: both(known.above, known.middle), fromBelow: both(known.below, known.middle),
    };
  }
  const all = environment._around ?? new Color(0.55, 0.6, 0.68);
  // Mirrors show that the light comes from above.
  return { above: times(all, 1), middle: times(all, 0.45), below: times(all, 0.45), fromAbove: times(all, 1), fromBelow: times(all, 0.8) };
}

/** Sizes in whole pixels are never quite as wide as a camera says. */
const MOST_ROUNDED = 0.01;

function sendScene(view, light) {
  const { scene, camera, renderer } = view;
  const { background, environment, fog } = scene;
  const { above, below, sun } = light;
  let back = view.back;
  let alpha = view.alpha;
  let picture;
  let whole;
  if (background) alpha = 1;
  if (background?.isColor) back = background;
  else if (isPanorama(background) && background.image?.file) picture = background.image.file;
  else if (background?.isCubeTexture || isPanorama(background)) {
    whole = skyOf(background);
    if (whole === undefined && background._around) back = background._around;
  } else if (background?._around) back = background._around;
  else if (background?.isTexture) showBackdrop(background, view);
  const mirror = environment ? mirrorOf(environment) : undefined;
  let around;
  let edge;
  let lowest;
  if (environment) {
    // Surroundings also light everything from all sides.
    const rings = ringsOf(environment, scene.environmentIntensity);
    around = rings.above;
    edge = rings.middle;
    lowest = rings.below;
    above.add(new Color().copy(rings.fromAbove));
    below.add(new Color().copy(rings.fromBelow));
  }
  camera.updateWorldMatrix?.(true, false);
  const shot = camera._shown ?? {};
  const matrix = camera.matrixWorld.clone();
  const fields = { near: shot.near, far: shot.far };
  if (camera.isOrthographicCamera) {
    fields.height = shot.height;
    matrix.multiply(new Matrix4().makeTranslation(shot.x, shot.y, 0));
  } else {
    fields.fov = 2 * Math.atan(Math.tan(((shot.fov ?? 50) * Math.PI) / 360) / (shot.zoom ?? 1));
  }
  // The engine always looks as wide as the picture is. A page may want it stretched.
  const stretched = shot.aspect / view.aspect;
  if (Math.abs(stretched - 1) > MOST_ROUNDED) matrix.multiply(new Matrix4().makeScale(stretched, 1, 1));
  if (sun) {
    const away = point.setFromMatrixPosition(camera.matrixWorld).distanceTo(sun.middle);
    fields.shadow_distance = Math.round(Math.min(300, Math.max(8, camera.isOrthographicCamera ? (shot.far ?? 100) : Math.min(away, 100) + sun.far * 0.7)));
  }
  fields.near_plane = nearPlaneOf(camera);
  Object.assign(fields, {
    sky: picture !== undefined || whole !== undefined || view.sky !== null, background: flat(back), picture, whole,
    sky_light: scene.backgroundIntensity ?? 1,
    // Behind a picture of the sky, that is mirrored in place of the image.
    mirror, mirror_light: mirror === undefined && environment !== background ? undefined : scene.environmentIntensity ?? 1,
    exposure: view.film ? renderer.toneMappingExposure : 1, film: view.film, mirrored: environment ? 1 : 0, around: around && flat(around), horizon: edge && flat(edge), lowest: lowest && flat(lowest), above: flat(above), below: flat(below),
    ...(view.layer === SCREEN ? renderer._effects : {}),
    // The engine's own way to soften where things meet, in meters.
    edge_blend: scene.userData?.edgeBlend || 0,
  });
  if (view.sky) {
    // Blue at noon, orange close to the horizon, dark below it.
    const height = view.sky.material.uniforms.sunPosition.value.clone().normalize().y;
    const day = Math.min(1, Math.max(0, height * 4 + 0.25));
    const low = Math.max(0, 1 - Math.abs(height) * 5);
    const above = new Color(0.02, 0.03, 0.07).lerp(new Color(0.16, 0.36, 0.78), day);
    edge = new Color(0.03, 0.04, 0.08).lerp(new Color(0.62, 0.76, 0.92), day).lerp(new Color(1, 0.5, 0.22), low * 0.8);
    Object.assign(fields, { around: flat(above), horizon: flat(edge) });
  }
  if (fog?.isFogExp2) Object.assign(fields, { fog: flat(fog.color), density: fog.density, squared: true });
  else if (fog) Object.assign(fields, { fog: flat(fog.color), fog_near: fog.near, fog_far: fog.far });
  if (view.target) {
    command("picture", { ...fields, camera: matrix.elements, id: view.target, layer: view.layer, alpha });
    return;
  }
  const was = lastOf(view.layer);
  const now = `${Object.values(fields).join()}|${matrix.elements.join()}|${view.order}`;
  if (now === was.scene) return;
  was.scene = now;
  command(view.layer === SCREEN ? "scene" : "over", { ...fields, camera: matrix.elements, layer: view.layer, order: view.order });
}

const slanted = new Vector4();
/** The near plane that a page wrote into the projection, such as for a portal. */
function nearPlaneOf({ projectionMatrix, matrixWorldInverse, coordinateSystem }) {
  const e = projectionMatrix?.elements;
  if (!e || (Math.abs(e[2]) < 1e-9 && Math.abs(e[6]) < 1e-9)) return undefined;
  // In WebGL depth begins at -1, in WebGPU at 0.
  const w = coordinateSystem === WebGPUCoordinateSystem ? 0 : 1;
  const [x, y, z, d] = [0, 4, 8, 12].map((at) => e[at + 2] + e[at + 3] * w);
  slanted.set(x, y, z, d).applyMatrix4(turned.copy(matrixWorldInverse).transpose());
  const { x: a, y: b, z: c, w: far } = slanted;
  const long = Math.hypot(a, b, c) || 1;
  return [a / long, b / long, c / long, far / long];
}

// ------------------------------------------------------------------- picture

/** What the engine has to know to show those that stayed as they were. */
function stillFor(view) {
  if (view.over || !view.stays) return undefined;
  const ask = (object) => isAsBefore(object, object.geometry, object._quick, view);
  return { ask, round, layer: view.layer, shadows: view.shadows };
}

/** Notes what the engine found of them. */
function noteStill({ ids, places, calls, triangles }, view) {
  if (ids.length) pour(PLACES, [ids, places]);
  view.info.calls += calls;
  view.info.triangles += triangles;
}

/** Calls `see` with everything in a scene that this camera shows. With a `view`, the engine already shows there what
 * stayed as it was. */
function walk(scene, camera, see, view) {
  const seen = camera.layers.mask;
  // On computers the engine looks for them.
  const still = maths !== undefined && view ? stillFor(view) : undefined;
  const all = maths !== undefined && maths.seen(scene, seen, still ?? null);
  if (still) noteStill(all ? still : { ...still, calls: 0, triangles: 0 }, view);
  if (all) {
    for (let i = 0; i < all.length; i++) see(all[i]);
    return;
  }
  const look = (object) => {
    if (object.visible === false) return;
    if (object.layers.mask & seen) see(object);
    const { children } = object;
    if (children.length) for (let i = 0; i < children.length; i++) look(children[i]);
  };
  look(scene);
}

/** Shows an object in a drawing, or notes that it gives light. */
function use(object, view, lights) {
  if (object.isMesh && !object.isSky) showObject(object, view);
  else if (object.isLOD) { if (object.autoUpdate && view.stays) object.update(view.camera); }
  else if (object.isLight) lights.push(object);
  else if (object.isSky) view.sky = object;
  else if (object.isLine || object.isPoints || object.isSprite) showObject(object, view);
}

/** The layer of a drawing, or none while all of them are taken. */
function layerOf(key) {
  let known = layers.get(key);
  if (!known) {
    if (layers.size >= MOST_LAYERS - 1) {
      const idle = [...layers].filter(([other, one]) => one.used < round && !shots.has(other));
      if (!idle.length) return 0;
      freeLayer(idle.sort((a, b) => a[1].used - b[1].used)[0][0]);
    }
    const taken = new Set([...layers.values()].map((one) => one.layer));
    let layer = SCREEN;
    while (layer === SCREEN || taken.has(layer)) layer = (layer << 1) >>> 0;
    layers.set(key, (known = { layer, used: round }));
  }
  known.used = round;
  return known.layer;
}

function freeLayer(key) {
  const { layer } = layers.get(key);
  layers.delete(key);
  last.delete(layer);
  others.get(key)?.forEach(forgetParts);
  others.delete(key);
  command("free", layer);
}

/** Draws what the page wants to have in its render targets. */
function drawShots() {
  if (![...shots.values()].some((shot) => shot.sent)) {
    if (!shots.size) return;
  } else {
    // They stay until everything in them was loaded.
    const waiting = new Set(command("pictures"));
    for (const [target, shot] of shots) if (shot.sent && !waiting.has(shot.layer)) shots.delete(target);
  }
  for (const [target, shot] of shots) {
    shot.layer = layerOf(target);
    if (!shot.layer) continue;
    const lights = [];
    const view = { ...shot, key: target, aspect: target.width / target.height, info: { calls: 0, triangles: 0 }, sky: null, stays: false };
    fog = shot.scene.fog ?? null;
    for (const object of shot.objects) use(object, view, lights);
    if (shot.sent) {
      if (view.scene.background?.isTexture) showBackdropAgain(view);
      continue;
    }
    shot.sent = true;
    view.target = targetOf(target);
    sendScene(view, lightsOf(lights, view));
  }
}

function showBackdropAgain(view) {
  const { background } = view.scene;
  if (!background.isCubeTexture && !isPanorama(background) && !background._around) showBackdrop(background, view);
}

/** Some pages put a function of their own around `shadowMap.render`, and show things
 * only for as long as it runs. Those are seen as shadows and not themselves. */
function showCasters(scene, view, lights) {
  const { shadowMap } = view.renderer;
  if (shadowMap.render === drawShadows) return;
  gathers = (scene, camera) => walk(scene, camera, (object) => {
    if (object.isMesh && object.castShadow && sent(object)?.stayed !== round) showObject(object, { ...view, onlyShadows: true });
  });
  try {
    shadowMap.render(lights.filter((light) => light.castShadow), scene, view.camera);
  } finally {
    gathers = null;
  }
}
const sent = (object) => records.get(object);
let gathers = null;
function drawShadows(_, scene, camera) { gathers?.(scene, camera); }

const newPicture = (scene, camera, renderer) => ({ scenes: [scene], camera, renderer, overlays: [], copies: [], parts: 0 });

function forgetPicture() {
  drawCopies();
  drawn = null;
}

/** Adds what goes into a render target to what is in it, or replaces that. */
function addShot(target, shot, wipes) {
  const known = shots.get(target);
  if (known && !known.sent && !wipes) known.objects.push(...shot.objects);
  else shots.set(target, shot);
}

/** The engine copies the screen between two cameras. Where the page goes on differently after a copy, such as with
 * another picture, there is no such moment, and what was on the screen is drawn once more for the image. */
function drawCopies() {
  if (!drawn?.copies.length) return;
  if (drawn.overlays.some((one, i) => !one.quads && drawn.copies.some((copy) => i < copy.after))) {
    hint("`copyFramebufferToTexture` leaves out what was drawn over the picture with another camera if another picture follows");
  }
  for (const { target, seen, part } of drawn.copies) {
    const isAside = Math.abs(part.left + part.wide / 2 - 0.5) > 0.01 || Math.abs(part.top + part.high / 2 - 0.5) > 0.01;
    if (isAside && !seen[0].camera.isOrthographicCamera) hint("`copyFramebufferToTexture` takes parts from the middle of the screen if another picture follows");
    seen.forEach((shot, i) => addShot(target, shot, i === 0));
  }
  drawn.copies = [];
}

function drawScreen() {
  const { scenes, camera, renderer, overlays, copies } = drawn;
  drawn = null;
  boss ??= renderer._owner;
  const shadows = renderer.shadowMap.enabled;
  const info = { calls: 0, triangles: 0 };
  const film = renderer.toneMapping !== NoToneMapping;
  const usual = { renderer, shadows, info, film, back: renderer._clear, alpha: 1, sky: null, stays: true, aspect: renderer._size.x / renderer._size.y };
  const draw = (scenes, camera, layer, order) => {
    const lights = [];
    const view = { ...usual, scene: scenes[0], camera, layer, order };
    for (const scene of scenes) {
      view.scene = scene;
      view.over = scene.overrideMaterial;
      fog = scene.fog ?? null;
      tellScene(scene, "onBeforeRender", renderer, camera);
      walk(scene, camera, (object) => use(object, view, lights), view);
    }
    view.scene = scenes[0];
    if (shadows && layer === SCREEN) scenes.forEach((scene) => showCasters(scene, view, lights));
    sendScene(view, lightsOf(lights, view));
    for (const scene of scenes) tellScene(scene, "onAfterRender", renderer, camera);
  };
  draw(scenes, camera, SCREEN, 1);
  overlays.forEach(({ scene, camera }, i) => {
    const layer = layerOf(`over ${i}`);
    if (layer) draw([scene], camera, layer, i + 2);
  });
  for (let i = overlays.length; layers.has(`over ${i}`); i++) freeLayer(`over ${i}`);
  // The screen itself is the first camera, and what lies over it follows from 2 on.
  for (const { target, after, part } of copies) command("copy", { id: targetOf(target), before: after + 2, ...part });
  Object.assign(renderer.info.render, { ...info, frame: round });
}

/** What `compile` was given and could not do: things with one of their materials, and what they are lit by.
 * Pages often call it where the engine does not listen, such as after an `await`. Then the next pictures do it. */
let asked = [];

/** Gets the shaders of all things below this one ready, as if they were drawn. As in three.js also of hidden ones: they
 * are often what shows up later. Returns their materials. */
function ask(renderer, root, scene) {
  const materials = new Set();
  root.traverse((object) => {
    if (!object.material) return;
    for (const material of [object.material].flat()) {
      if (!material) continue;
      materials.add(material);
      if (object.isMesh) asked.push({ renderer, material, object, fog: scene.fog ?? null });
    }
  });
  return materials;
}

function isHeard() {
  try {
    $engine.pull("missing", "", 0);
    return true;
  } catch {
    return false;
  }
}

function prepare({ renderer, material, object, fog: scenes }, ahead) {
  cutter = renderer;
  fog = scenes;
  // Pages change a material and ask again before the next picture.
  stateOf(material, object).seen = null;
  return materialOf(material, object, true, ahead);
}

function prepareAsked(longest) {
  if (!asked.length) return;
  const before = [cutter, fog, waiting];
  const begun = Date.now();
  // Threads translate all new shaders at the same time. Then only these are left.
  if (longest === Infinity) asked = asked.filter((one) => prepare(one, true).late);
  let at = 0;
  for (; at < asked.length && Date.now() - begun < longest; at++) {
    // In browsers a picture has time for one new shader.
    if (prepare(asked[at], false).late) break;
  }
  asked = asked.slice(at);
  [cutter, fog, waiting] = before;
}

function sync() {
  // Some pages draw only when something changed.
  drawn ??= unfinished;
  unfinished = null;
  waiting = false;
  if (!drawn && !shots.size && !asked.length) {
    if (last.get(SCREEN)?.scene) round++;
    return;
  }
  round++;
  const isNew = drawn !== null;
  const { renderer } = drawn ?? shots.values().next().value ?? asked[0];
  cutter = renderer;
  drawShots();
  const now = drawn;
  if (isNew) drawScreen();
  prepareAsked(TIME_TO_PREPARE);
  if (waiting) unfinished = now;

  for (const known of allRecords()) {
    for (const record of known.values()) {
      if (isNew && record.stayed !== round) record.base = 0;
      if (record.shot !== round) record.extra = 0;
      const now = (record.base | record.extra) >>> 0;
      if (now === record.layers && !record.changed) continue;
      record.layers = now;
      record.changed = false;
      for (const part of record.parts) {
        const wanted = part.hidden ? 0 : now;
        if (!part.was || part.layers === wanted) continue;
        part.layers = wanted;
        flags.ids.push(part.id);
        flags.values.push(wanted);
      }
    }
  }
  if (places.count) pour(PLACES, [places.ids.subarray(0, places.count), places.matrices.subarray(0, places.count * 16)]);
  places.count = 0;
  if (flags.ids.length) pour(VISIBLE, [Uint32Array.from(flags.ids), Uint32Array.from(flags.values)]);
  flags.ids.length = flags.values.length = 0;
  renderer.info.memory.geometries = kept.meshes.size;
  renderer.info.memory.textures = kept.images.size;
  if (round % 120 === 0) sweep();
}

page.draw = sync;
page.leave = (owner, alone) => {
  // Nobody has drawn yet while a page still loads.
  if (boss ? owner !== boss : !alone) return;
  world++;
  for (const object of records.keys()) object._quick = null;
  records = new Map();
  others = new Map();
  shots = new Map();
  asked = [];
  layers = new Map();
  kept = { meshes: new Set(), images: new Set(), materials: new Set() };
  forgetPrograms();
  fog = null;
  last = new Map();
  drawn = boss = unfinished = null;
  waiting = false;
  shown.canvas = null;
  command("leave");
};

const rectangle = (x, y, width, height) => (x.isVector4 ? [x.x, x.y, x.z, x.w] : [x, y, width, height]);

/** An image for a rectangle of the screen, and what shows it there. */
function newPart() {
  const target = new WebGLRenderTarget(1, 1);
  const material = new MeshBasicMaterial({ map: target.texture, transparent: true, depthTest: false });
  return { target, quad: new Mesh(new PlaneGeometry(1, 1), material) };
}

export class WebGLRenderer {
  constructor(options = {}) {
    this.isWebGLRenderer = true;
    this.domElement = options.canvas ?? new Canvas(window.innerWidth, window.innerHeight);
    this._owner = $engine.owner();
    this._size = new Vector2(window.innerWidth, window.innerHeight);
    this._ratio = 1;
    this._clear = new Color(0x000000);
    this._alpha = options.alpha ? 0 : 1;
    /** Bloom and ambient occlusion, from the passes of an EffectComposer. */
    this._effects = {};
    this._target = null;
    this.coordinateSystem = WebGLCoordinateSystem;
    this._viewport = new Vector4(0, 0, this._size.x, this._size.y);
    this._scissor = this._viewport.clone();
    this._scissorTest = false;
    /** Rectangles of the screen with images of their own, and what they lie on. */
    this._parts = [];
    this._sheets = [];
    this.shadowMap = { enabled: false, type: PCFShadowMap, autoUpdate: true, needsUpdate: false, render: drawShadows };
    this.toneMapping = NoToneMapping;
    this.toneMappingExposure = 1;
    this.outputColorSpace = "srgb";
    this.autoClear = this.autoClearColor = this.autoClearDepth = this.autoClearStencil = true;
    this.sortObjects = true;
    this.localClippingEnabled = false;
    this.clippingPlanes = [];
    this.info = { autoReset: true, render: { calls: 0, triangles: 0, frame: 0, points: 0, lines: 0 }, memory: { geometries: 0, textures: 0 }, programs: [], reset() {} };
    // Three.js keeps what it made on the graphics card here. A render target stands for itself.
    this.properties = { get: (of) => (of?.isWebGLRenderTarget ? { __webglFramebuffer: of } : {}), has: () => false, remove() {} };
    this.capabilities = {
      isWebGL2: true, maxTextures: 16, maxTextureSize: 8192, precision: "highp", getMaxAnisotropy: () => 16,
    };
    this.extensions = { has: () => false, get: () => null };
    this.debug = { checkShaderErrors: false };
    this.xr = { enabled: false, isPresenting: false, addEventListener() {}, setAnimationLoop() {}, getController: () => new Object3D() };
    shown.canvas = this.domElement;
  }
  render(scene, camera) {
    this.info.render.frame++;
    if (scene.matrixWorldAutoUpdate !== false) scene.updateMatrixWorld();
    if (!camera.parent && camera.matrixWorldAutoUpdate) camera.updateMatrixWorld();
    const wipes = (this.autoClear && this.autoClearColor) || scene.background?.isColor;
    const clearedDepth = this._clearedDepth;
    if (this._target) {
      this._clearedDepth = false;
      this._target.texture._behind = false;
      return this._shoot(scene, camera, wipes, this._target);
    }
    const part = this._rectangle();
    if (part) {
      this._drawPart(scene, camera, wipes, part);
      this._clearedDepth = false;
      return;
    }
    this._clearedDepth = false;
    if (!drawn || wipes) {
      drawCopies();
      drawn = newPicture(scene, camera, this);
      return;
    }
    const isAgain = drawn.scenes.includes(scene);
    if (drawn.overlays.length || (!isAgain && (drawn.camera !== camera || clearedDepth))) {
      drawn.overlays.push({ scene, camera });
      return;
    }
    // It goes into the same picture as what was copied before.
    drawCopies();
    if (isAgain) drawn.camera = camera;
    else drawn.scenes.push(scene);
  }
  /** Notes what goes into a render target. */
  _shoot(scene, camera, wipes, target, screenAlpha) {
    if (target.isWebGLCubeRenderTarget) return hint("surroundings that are drawn into a cube are not shown. Smooth things mirror the sky of the engine");
    addShot(target, this._seen(scene, camera, target, screenAlpha), wipes);
  }
  /** What a camera sees now. The page may hide or change some of it right after that. */
  _seen(scene, camera, target, screenAlpha) {
    camera.updateWorldMatrix(true, false);
    const objects = [];
    tellScene(scene, "onBeforeRender", this, camera, target);
    walk(scene, camera, (object) => {
      if (object.isLOD && object.autoUpdate) object.update(camera);
      objects.push(object);
    });
    tellScene(scene, "onAfterRender", this, camera, target);
    const { background, environment, fog, environmentIntensity, backgroundIntensity } = scene;
    return {
      objects, renderer: this, shadows: this.shadowMap.enabled, back: this._clear.clone(),
      film: screenAlpha !== undefined && this.toneMapping !== NoToneMapping, alpha: screenAlpha ?? this._alpha,
      over: scene.overrideMaterial, sent: false,
      scene: { background: background?.isColor ? background.clone() : background, environment, fog, environmentIntensity, backgroundIntensity },
      camera: asItIs(camera),
    };
  }
  async renderAsync(scene, camera) { this.render(scene, camera); }
  async init() { return this; }
  compile(scene, camera, target) {
    const materials = ask(this, scene, target ?? scene);
    // At once if possible: pages change or throw away what they show here right after it.
    if (isHeard()) prepareAsked(Infinity);
    return materials;
  }
  /** Done once everything asked for is ready, and nothing is left out of the picture any more because its shaders are
   * not. The page goes on drawing meanwhile. */
  compileAsync(scene, camera, target) {
    if (scene) this.compile(scene, camera, target);
    const { requestAnimationFrame } = page.names;
    return new Promise((done) => {
      // What was added just now is only in the next picture, and counted after it.
      // This runs several times between two pictures after a long load, so the pictures themselves are counted.
      let first = null, looks = 0;
      const isReady = () => {
        const [missing, pictures, preparing] = $engine.pull("missing", "", 0);
        if (pictures === undefined) return ++looks > LOOKS_FOR_A_PICTURE;
        first ??= pictures;
        return !missing && !preparing && !waiting && !asked.length && pictures >= first + PICTURES_UNTIL_COUNTED;
      };
      const look = () => (isReady() ? done() : requestAnimationFrame(look));
      requestAnimationFrame(look);
    });
  }
  setAnimationLoop(run) {
    const { cancelAnimationFrame, requestAnimationFrame } = page.names;
    cancelAnimationFrame(this._loop);
    if (!run) return;
    const step = (time) => {
      this._loop = requestAnimationFrame(step);
      run(time);
    };
    this._loop = requestAnimationFrame(step);
  }
  setSize(width, height) {
    this._size.set(width, height);
    this.setViewport(0, 0, width, height);
  }
  getSize(to) { return to.copy(this._size); }
  getDrawingBufferSize(to) { return to.copy(this._size).multiplyScalar(this._ratio).floor(); }
  setDrawingBufferSize(width, height, ratio) {
    this._size.set(width, height);
    this._ratio = ratio;
  }
  setPixelRatio(ratio) { this._ratio = ratio ?? this._ratio; }
  getPixelRatio() { return this._ratio; }
  setViewport(x, y, width, height) { this._viewport.set(...rectangle(x, y, width, height)); }
  getViewport(to) { return to.copy(this._viewport); }
  getCurrentViewport(to) { return to.copy(this._viewport).multiplyScalar(this._ratio); }
  setScissor(x, y, width, height) { this._scissor.set(...rectangle(x, y, width, height)); }
  getScissor(to) { return to.copy(this._scissor); }
  setScissorTest(on) { this._scissorTest = on; }
  getScissorTest() { return this._scissorTest; }
  /** The rectangle that the next drawing goes into, or none for all of the screen. */
  _rectangle() {
    const [{ x: right, y: top }, seen] = [this._size, this._viewport];
    const cut = this._scissorTest ? this._scissor : seen;
    const [x, y] = [Math.max(seen.x, cut.x, 0), Math.max(seen.y, cut.y, 0)];
    const [w, h] = [Math.min(seen.x + seen.z, cut.x + cut.z, right) - x, Math.min(seen.y + seen.w, cut.y + cut.w, top) - y];
    const whole = [seen, new Vector4(x, y, w, h)].every((one) => one.x <= 0 && one.y <= 0 && one.z >= right - 1 && one.w >= top - 1);
    return whole ? null : { seen, x, y, w, h };
  }
  /** Draws into a rectangle of the screen: into an image of its own, which then lies there. */
  _drawPart(scene, camera, wipes, { seen, x, y, w, h }) {
    if (wipes && !this._scissorTest) forgetPicture();
    drawn ??= newPicture(new Scene(), new OrthographicCamera(), this);
    if (w <= 0 || h <= 0) return;
    const place = [seen.x, seen.y, seen.z, seen.w, x, y, w, h].join();
    const { last } = drawn;
    if (last && !wipes && !this._clearedDepth && !this._clearedPart && last.place === place && last.camera === camera) {
      this._shoot(scene, camera, false, last.target);
      return;
    }
    const sheet = this._sheetFor(drawn.overlays.at(-1));
    const number = drawn.parts++;
    const part = (this._parts[number] ??= newPart());
    const { target, quad } = part;
    const size = [seen.z, seen.w].map((side) => Math.max(1, Math.round(side * this._ratio)));
    if (target.width !== size[0] || target.height !== size[1]) target.setSize(...size);
    target.texture.repeat.set(w / seen.z, h / seen.w);
    const below = seen._down ? seen.y + seen.w - y - h : y - seen.y;
    target.texture.offset.set((x - seen.x) / seen.z, below / seen.w);
    quad.scale.set(w, h, 1);
    quad.position.set(x + w / 2, seen._down ? this._size.y - y - h / 2 : y + h / 2, 0);
    quad.renderOrder = number;
    sheet.scene.add(quad);
    quad.updateMatrixWorld();
    const covers = wipes || this._clearedPart || scene.background;
    this._shoot(scene, camera, true, target, covers ? this._alpha : 0);
    this._clearedPart = false;
    drawn.last = { place, camera, target };
  }
  /** What rectangles that are drawn one after another lie on. */
  _sheetFor(top) {
    // What was copied stays as it was, so more goes above it.
    if (top?.quads && !drawn.copies.some((copy) => copy.after === drawn.overlays.length)) return top;
    const number = drawn.overlays.filter((one) => one.quads).length;
    const sheet = (this._sheets[number] ??= { scene: new Scene(), camera: new OrthographicCamera(), quads: true });
    sheet.scene.clear();
    Object.assign(sheet.camera, { left: 0, right: this._size.x, bottom: 0, top: this._size.y, near: -10, far: 10 });
    sheet.camera.updateProjectionMatrix();
    drawn.overlays.push(sheet);
    return sheet;
  }
  setClearColor(color, alpha = 1) {
    this._clear.set(color);
    this._alpha = alpha;
  }
  getClearColor(to) { return to.copy(this._clear); }
  setClearAlpha(alpha) { this._alpha = alpha; }
  getClearAlpha() { return this._alpha; }
  clear(color = true) {
    if (this._target) shots.delete(this._target);
    else if (color && this._scissorTest && this._rectangle()) this._clearedPart = true;
    else if (color) forgetPicture();
    else this._clearedDepth = true;
  }
  clearColor() { this.clear(); }
  clearDepth() { this._clearedDepth = true; }
  clearStencil() {}
  setRenderTarget(target = null) { this._target = target; }
  getRenderTarget() { return this._target; }
  readRenderTargetPixels() { hint("pixels of a render target cannot be read. Show its texture on something, or paint into a canvas"); }
  async readRenderTargetPixelsAsync(target, x, y, width, height, pixels) {
    this.readRenderTargetPixels();
    return pixels;
  }
  /** Gives an image what is on the screen so far, or a part of it that begins at `from`. */
  copyFramebufferToTexture(texture, from) {
    if (from?.isTexture) [texture, from] = [from, texture];
    const shown = this._target ? null : drawn;
    if (!shown) return;
    const { width, height } = texture.image;
    texture._target ??= copyOf(texture);
    const target = texture._target;
    if (target.width !== width || target.height !== height) target.setSize(width, height);
    const whole = this.getDrawingBufferSize(new Vector2());
    const { x, y } = { x: from?.x ?? 0, y: from?.y ?? 0 };
    const camera = partOf(shown.camera, whole, { x, y, width, height });
    // An older copy into the same image is not needed any more.
    if (shots.get(target)?.sent === false) shots.delete(target);
    shown.last = null;
    shown.copies = shown.copies.filter((one) => one.target !== target);
    shown.copies.push({
      target, after: shown.overlays.length,
      part: { left: x / whole.x, top: 1 - (y + height) / whole.y, wide: width / whole.x, high: height / whole.y },
      seen: shown.scenes.map((scene) => this._seen(scene, camera, target, this._alpha)),
    });
  }
  initTexture() {}
  resetState() {}
  getContext() { return (this._context ??= contextOf(this)); }
  getContextAttributes() { return { alpha: this._alpha < 1 }; }
  forceContextLoss() {}
  dispose() { this.setAnimationLoop(null); }
}
export class WebGPURenderer extends WebGLRenderer {
  constructor(options) {
    super(options);
    this.isWebGLRenderer = false;
    this.isWebGPURenderer = true;
    this.coordinateSystem = WebGPUCoordinateSystem;
    // Here rectangles are counted from the top.
    this._viewport._down = true;
  }
}

