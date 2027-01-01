// Shaders that pages write themselves: whole ones, and changes to those of the
// usual materials. The engine translates them, see `glsl/mod.rs`.
import { Color, Matrix3, Matrix4, NoColorSpace, Vector2 } from "./math.js";
import { Material, NearestFilter } from "./core.js";
import { copiesInShader } from "./copies.js";
import { LIT, OWNABLE, PLAIN, ShaderChunk } from "./chunks.js";
import { hint } from "./page.js";

const { command, maths } = $engine;

// What is known about an image. Also in `three.rs`.
const [FLIPPED, IS_DATA, USUAL, SHARP, FROM_SCREEN, BEHIND, PLACED, PLACE_BITS] = [1, 2, 4, 8, 16, 32, 64, 7];
/** The images of a material besides `map`, and where the engine has them. Three of them are one there. */
const MORE_MAPS = { normalMap: 1, roughnessMap: 2, metalnessMap: 2, aoMap: 2, emissiveMap: 3 };
/** Those that stay at their place if the page reads them by itself. */
const KEPT = { normalMap: 1, emissiveMap: 3 };

const value = (all) => Object.fromEntries(Object.entries(all).map(([name, one]) => [name, { value: one }]));
export const UniformsUtils = {
  clone: (all) => Object.fromEntries(Object.entries(all).map(([name, { value }]) => {
    const copy = Array.isArray(value) ? value.slice() : value?.isTexture ? value : value?.clone?.() ?? value;
    return [name, { value: copy }];
  })),
  merge: (all) => Object.assign({}, ...all.map(UniformsUtils.clone)),
};
export const UniformsLib = {
  common: value({ diffuse: new Color(0xffffff), opacity: 1, map: null, mapTransform: new Matrix3(), alphaMap: null, alphaTest: 0 }),
  fog: value({ fogDensity: 0.00025, fogNear: 1, fogFar: 2000, fogColor: new Color(0xffffff) }),
  points: value({ diffuse: new Color(0xffffff), opacity: 1, size: 1, scale: 1, map: null }),
  lights: {}, envmap: {}, aomap: {}, lightmap: {}, bumpmap: {}, normalmap: {}, displacementmap: {}, emissivemap: {},
  roughnessmap: {}, metalnessmap: {}, gradientmap: {}, specularmap: {}, sprite: {},
};
const usual = value({
  emissive: new Color(0), roughness: 1, metalness: 0, normalScale: new Vector2(1, 1),
  ...Object.fromEntries(Object.keys(MORE_MAPS).flatMap((name) => [[name, null], [`${name}Transform`, new Matrix3()]])),
});
const entry = (texts) => ({ uniforms: UniformsUtils.merge([UniformsLib.common, usual, UniformsLib.fog]), ...texts });
export const ShaderLib = {
  basic: entry(PLAIN), lambert: entry(LIT), phong: entry(LIT), standard: entry(LIT), physical: entry(LIT), toon: entry(LIT),
};

/** Whether the page has a say in how a material is drawn. */
export const hasProgram = (material) => material.isShaderMaterial === true
  || (material.onBeforeCompile !== Material.prototype.onBeforeCompile && !material.isPointsMaterial && !material.isLineBasicMaterial);

/** Puts all pieces in their places, also those inside of others. */
function whole(text) {
  return text.replace(/^[ \t]*#include +<([\w./]+)>/gm, (line, name) => {
    if (ShaderChunk[name] === undefined) {
      hint(`shaders: there is no piece \`${name}\``);
      return "";
    }
    return whole(ShaderChunk[name]);
  });
}

/** What the program of a material has to know besides its text. */
function definesOf(m, { instanced, tinted, cuts, fog }) {
  const all = { ...m.defines };
  const say = (name, is = true) => { if (is) all[name] = ""; };
  say("USE_INSTANCING", instanced);
  say("USE_INSTANCING_COLOR", instanced && tinted);
  say("USE_COLOR", m.vertexColors);
  say("DOUBLE_SIDED", m.side === 2);
  say("FLIP_SIDED", m.side === 1);
  say("OPAQUE", !m.transparent && !(m.transmission > 0));
  all.NUM_CLIPPING_PLANES = all.UNION_CLIPPING_PLANES = cuts;
  if (m.isShaderMaterial) {
    say("USE_FOG", m.fog && fog);
    say("FOG_EXP2", m.fog && fog?.isFogExp2);
    say("TONE_MAPPING", m.toneMapped);
    return all;
  }
  say("ENGINE_SURFACE");
  say("STANDARD", m.isMeshStandardMaterial);
  say("PHYSICAL", m.isMeshPhysicalMaterial);
  say("USE_UV", m.map || m.normalMap || m.emissiveMap || m.roughnessMap || m.metalnessMap || m.aoMap);
  say("USE_MAP", m.map || m.alphaMap);
  say("USE_NORMALMAP", m.normalMap);
  say("USE_NORMALMAP_TANGENTSPACE", m.normalMap);
  say("USE_EMISSIVEMAP", m.emissiveMap);
  say("USE_ROUGHNESSMAP", m.roughnessMap);
  say("USE_METALNESSMAP", m.metalnessMap);
  say("USE_AOMAP", m.aoMap);
  say("USE_ALPHATEST", m.alphaTest > 0);
  return all;
}

/** Usual materials keep their values in themselves, not in uniforms. */
function refresh(uniforms, m, rough, metal) {
  const map = m.map ?? m.alphaMap;
  if (map?.matrixAutoUpdate) map.updateMatrix();
  uniforms.diffuse.value = m.color ?? uniforms.diffuse.value;
  uniforms.opacity.value = m.opacity;
  uniforms.map.value = map;
  if (map) uniforms.mapTransform.value = map.matrix;
  uniforms.alphaTest.value = m.alphaTest;
  if (m.emissive) uniforms.emissive.value.copy(m.emissive).multiplyScalar(m.emissiveIntensity ?? 1);
  uniforms.roughness.value = rough;
  uniforms.metalness.value = metal;
  if (m.normalScale) uniforms.normalScale.value = m.normalScale;
  for (const name in MORE_MAPS) {
    const one = uniforms[name].value = m[name] ?? null;
    if (!one) continue;
    if (one.matrixAutoUpdate) one.updateMatrix();
    uniforms[`${name}Transform`].value = one.matrix;
  }
  // Without a `map`, the engine lays another image on the surface.
  uniforms.map.laid = map ?? m.normalMap ?? m.roughnessMap ?? m.emissiveMap ?? m.aoMap;
}

export function refreshFog(uniforms, fog) {
  const now = { fogColor: fog.color, fogNear: fog.near, fogFar: fog.far, fogDensity: fog.density };
  for (const name in now) if (uniforms[name] && now[name] !== undefined) uniforms[name].value = now[name];
}

const isPicture = (one) => one?.value?.isTexture === true || one?.value?.isWebGLRenderTarget === true;
const pictureIn = ({ value }) => (value.isTexture ? value : value.texture);

/** The place on a mesh is changed by these, so the page may write them. */
function ownedBy(text) {
  const own = {};
  for (const name in OWNABLE) {
    if (new RegExp(`\\b${name}\\b`).test(text) && !new RegExp(`varying[^;]*\\b${name}\\b`).test(text)) own[`OWN_${name}`] = "";
  }
  return own;
}

/** What the engine cannot know of copies that only the shader puts in their places. */
const OWNED_BY_COPIES = { OWN_vColor: "", OWN_vNormal: "" };

/** The names of the images that a shader can read. */
function imagesIn(text, hasMap) {
  const names = new Set(hasMap ? ["map"] : []);
  // The pieces that read these are not in the text yet, so it is the page that does.
  if (hasMap) for (const name in MORE_MAPS) if (new RegExp(`\\b${name}\\b`).test(text)) names.add(name);
  for (const [, all] of text.matchAll(/uniform\s+(?:\w+p\s+)?sampler2D\s+([^;]+);/g)) {
    for (const name of all.split(",")) names.add(name.trim());
  }
  return [...names];
}

/** What has to be known about an image before a shader is translated. */
function waysOf(one, isUsual, kept) {
  const known = isPicture(one) ? pictureIn(one) : null;
  const laid = known ?? one?.laid;
  return (laid?.flipY !== false || laid?._target ? FLIPPED : 0)
    | (known && known.colorSpace !== NoColorSpace && !known._target ? 0 : IS_DATA)
    | (known?.magFilter === NearestFilter ? SHARP : 0)
    // Copies of the screen hold colors as screens want them.
    | (known?.isFramebufferTexture ? FROM_SCREEN : 0)
    // What is behind the surface, which the engine has anyway.
    | (known?._behind ? BEHIND : 0)
    // The first place of a material is that of its map.
    | (isUsual ? USUAL | (0 << PLACE_BITS) : 0)
    | (kept ? PLACED | (kept << PLACE_BITS) : 0);
}

/** All images of a material, and what has to be known about them. */
function picturesOf({ uniforms, images }, usual) {
  const pictures = usual ? images.filter((name) => !MORE_MAPS[name] || uniforms[name].value) : images;
  const ways = pictures.map((name) => waysOf(uniforms[name], name === usual, usual && KEPT[name]));
  const more = usual ? Object.keys(MORE_MAPS).filter((name) => uniforms[name].value && !images.includes(name)) : [];
  return {
    pictures: [...pictures, ...more],
    ways: [...ways, ...more.map((name) => waysOf(uniforms[name]) | USUAL | (MORE_MAPS[name] << PLACE_BITS))],
  };
}

/** What the engine needs for a program. */
function fieldsOf(state, head, { instanced, spread, tinted, nextId }, usual) {
  const { shader } = state;
  const [vertex, fragment] = [shader.vertexShader, shader.fragmentShader].map((part) => head + whole(part));
  return {
    id: nextId(), vertex: (spread ? copiesInShader(tinted) : "") + vertex, fragment, copies: instanced && !spread,
    ...picturesOf(state, usual),
  };
}

/** Programs by their text. Many materials share one. */
let programs = new Map();
/** What threads already translate, by the same text. */
let begun = new Map();
export function forgetPrograms() {
  programs = new Map();
  begun = new Map();
}

/** The picture in which a program was made that took long, as they do in browsers. */
let busy = null;

/** The program of a material, made when it is needed. `state` remembers what the
 * page made of it. Null if it cannot be shown, and undefined if another picture has
 * time for it. Several at once would make a game stand still. With `ahead`, a thread only
 * begins with it, and it is undefined until this is asked again without that. */
export function programOf(state, material, ways) {
  const { renderer, instanced, spread, tinted, cuts, fog, rough, metal, nextId, round, waits, ahead } = ways;
  const { isShaderMaterial } = material;
  if (state.version !== material.version || !state.shader) {
    state.version = material.version;
    const base = material.isMeshBasicMaterial ? ShaderLib.basic : ShaderLib.standard;
    state.shader = {
      name: material.type,
      uniforms: isShaderMaterial ? material.uniforms : UniformsUtils.clone(base.uniforms),
      vertexShader: isShaderMaterial ? material.vertexShader : base.vertexShader,
      fragmentShader: isShaderMaterial ? material.fragmentShader : base.fragmentShader,
      defines: material.defines,
    };
    if (!isShaderMaterial) refresh(state.shader.uniforms, material, rough, metal);
    material.onBeforeCompile(state.shader, renderer);
    state.key = null;
    state.images = imagesIn(state.shader.fragmentShader, !isShaderMaterial);
  }
  const { shader } = state;
  // Pages may exchange all of them at once.
  const uniforms = isShaderMaterial ? material.uniforms : shader.uniforms;
  if (!isShaderMaterial) refresh(uniforms, material, rough, metal);
  else if (fog && material.fog) refreshFog(uniforms, fog);
  state.uniforms = uniforms;

  // This happens for each material in each picture, so it only counts.
  const m = material;
  let key = cuts;
  for (const is of [
    m.transparent, m.vertexColors, m.alphaTest > 0, m.transmission > 0, fog, fog?.isFogExp2, m.fog, m.toneMapped, m.map, m.alphaMap,
    m.normalMap, m.emissiveMap, m.roughnessMap, m.metalnessMap, m.aoMap,
  ]) key = key * 2 + (is ? 1 : 0);
  let upright = 0;
  if (!isShaderMaterial) for (const name in MORE_MAPS) upright = upright * 2 + (m[name]?.flipY === false ? 1 : 0);
  key = (key * 4 + m.side) * 32 + upright;
  const usual = isShaderMaterial ? "" : "map";
  let seen = 0;
  for (const name of state.images) seen = seen * (1 << PLACE_BITS) + waysOf(uniforms[name], name === usual);
  if (state.key === key && state.looked === seen) return state.program;
  state.key = key;
  // `seen` is taken: it says when the material was looked at last.
  state.looked = seen;

  const defines = { ...definesOf(material, { ...ways, fog }), ...ownedBy(shader.vertexShader), ...(spread && OWNED_BY_COPIES) };
  const head = Object.entries(defines).map(([name, value]) => (value === false ? "" : `#define ${name} ${value === true ? "" : value}\n`)).join("");
  const text = `${head}|${instanced}${spread}|${upright}|${seen}|${shader.vertexShader}|${shader.fragmentShader}`;
  let program = programs.get(text);
  if (program === undefined) {
    if (waits && busy === round) {
      state.key = null;
      return undefined;
    }
    let fields = begun.get(text);
    if (fields && ahead) {
      state.key = null;
      return undefined;
    }
    fields ??= fieldsOf(state, head, ways, usual);
    if (ahead && command("program_ahead", fields)) {
      begun.set(text, fields);
      state.key = null;
      return undefined;
    }
    begun.delete(text);
    const { id, pictures, ways: seen } = fields;
    const made = command("program", fields);
    if (made.slow) busy = round;
    if (made.problem) hint(`${material.name || material.type}: its shader cannot be shown, so it looks plain. ${made.problem}`);
    program = made.problem ? null : { id, values: made.values, slots: made.slots, extras: made.extras, pictures: pictures.filter((name, i) => !(seen[i] & (USUAL | BEHIND))) };
    if (program) program.shape = program.extras.map(({ name, at }) => `${name}${at}`).join();
    programs.set(text, program);
  }
  state.program = program;
  return program;
}

/** The images that a page gives to its program. */
export const picturesFor = ({ uniforms, program }) => program.pictures
  .filter((name) => isPicture(uniforms[name])).map((name) => [name, pictureIn(uniforms[name])]);

const SIZES = { 2: 2, 3: 3, 4: 4 };

/** Writes one value from a vector on. Each begins a new one. */
function write(all, slot, { size, isMatrix }, one) {
  const at = slot * 4;
  if (one === null || one === undefined) return;
  if (typeof one === "number" || typeof one === "boolean") {
    all[at] = Number(one);
    return;
  }
  if (isMatrix) {
    const from = one.elements ?? one;
    for (let column = 0; column < size; column++) {
      for (let row = 0; row < size; row++) all[at + column * 4 + row] = from[column * size + row];
    }
    return;
  }
  if (one.isColor || one.x !== undefined) {
    const { isColor } = one;
    all[at] = isColor ? one.r : one.x;
    if (size > 1) all[at + 1] = (isColor ? one.g : one.y) ?? 0;
    if (size > 2) all[at + 2] = (isColor ? one.b : one.z) ?? 0;
    if (size > 3) all[at + 3] = (isColor ? 0 : one.w) ?? 0;
    return;
  }
  for (let i = 0; i < size; i++) all[at + i] = one[i] ?? 0;
}

/** How each kind of value lies in the list. */
const shapes = new Map();
function shapeOfKind(kind) {
  let shape = shapes.get(kind);
  if (!shape) shapes.set(kind, (shape = { size: SIZES[kind.at(-1)] ?? 1, isMatrix: kind.startsWith("mat") }));
  return shape;
}

/** All values of a program, or null if they are what they were. */
export function numbersOf(state) {
  const { program, uniforms } = state;
  const size = program.slots * 4;
  // Two lists take turns, so that nothing has to be thrown away.
  const all = state.spare?.length === size ? state.spare.fill(0) : new Float32Array(size);
  if (isFilled(all, program, uniforms)) return differs(state, all);
  const { values } = program;
  for (let k = 0; k < values.length; k++) {
    const { name, kind, count, slot } = values[k];
    const shape = shapeOfKind(kind);
    const given = uniforms[name]?.value;
    if (count === 1 && !Array.isArray(given?.[0])) {
      const first = Array.isArray(given) && typeof given[0] === "object" ? given[0] : given;
      write(all, slot, shape, first);
      continue;
    }
    if (!given) continue;
    const { size, isMatrix } = shape;
    const numbers = isMatrix ? size * size : size;
    const single = typeof given[0] === "number" || typeof given[0] === "boolean";
    for (let i = 0; i < count; i++) {
      const one = !single ? given[i] : numbers === 1 ? given[i] : given.slice(i * numbers, (i + 1) * numbers);
      write(all, slot + i * (isMatrix ? size : 1), shape, one);
    }
  }
  return differs(state, all);
}

/** On computers the engine writes the values, unless some of them are lists of several. */
function isFilled(all, program, uniforms) {
  if (maths === undefined || program.places === null) return false;
  if (program.places === undefined) {
    const { values } = program;
    program.places = values.some(({ count }) => count !== 1) ? null
      : { names: values.map(({ name }) => name), all: values.flatMap(({ kind, slot }) => [slot * 4, SIZES[kind.at(-1)] ?? 1, kind.startsWith("mat") ? 1 : 0]) };
    if (!program.places) return false;
  }
  return maths.fill(all, uniforms, program.places.names, program.places.all);
}

/** Keeps these numbers. Answers with null if they are the same as before. */
function differs(state, all) {
  const { numbers } = state;
  const size = all.length;
  state.spare = numbers;
  state.numbers = all;
  if (numbers?.length !== size) return all;
  if (maths !== undefined) return maths.same(all, numbers) ? null : all;
  for (let i = 0; i < size; i++) if (all[i] !== numbers[i]) return all;
  return null;
}

/** Puts the first `size` parts of so many points into `all`, which has `each` for a point, from the part `at` on. */
export function spread(all, each, at, from, size, count) {
  const parts = Math.min(size, from.itemSize), points = Math.min(count, from.count);
  if (from.isBufferAttribute && $engine.shapes("spread", [all, from.array], [points, each, at, parts, from.itemSize, from._unit])) return;
  if (from.isBufferAttribute && !from.normalized) {
    const { array, itemSize } = from;
    for (let i = 0; i < points; i++) {
      for (let k = 0; k < parts; k++) all[i * each + at + k] = array[i * itemSize + k];
    }
    return;
  }
  for (let i = 0; i < points; i++) {
    for (let k = 0; k < parts; k++) all[i * each + at + k] = from.getComponent(i, k);
  }
}

/** What a shape brings for a program besides the usual, for all of its points.
 * With `copies` it is what differs from one copy to the next, for so many. */
export function extrasOf(program, geometry, copies) {
  const { extras } = program;
  const count = copies ?? geometry.attributes.position.count;
  const last = extras.at(-1);
  const each = Math.ceil((last.at + last.size) / 4) * 4;
  const all = new Float32Array(count * each);
  for (const { name, at, size } of extras) {
    const from = geometry.attributes[name];
    if (!from) continue;
    const { isInstancedBufferAttribute: differs = false } = from;
    if (geometry.isInstancedBufferGeometry ? differs !== (copies !== undefined) : differs) {
      if (!geometry.isInstancedBufferGeometry) hint(`the attribute \`${name}\` is different for each copy, which shaders only read of an InstancedBufferGeometry or an InstancedMesh`);
      continue;
    }
    spread(all, each, at, from, size, count);
  }
  return all;
}
