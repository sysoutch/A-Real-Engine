// Loaders for the files of the project, sound, and what stands in for the parts
// of three.js that only a browser has.
import { Color, Vector3 } from "./math.js";
import { EventDispatcher, LinearFilter, Material, Object3D, Texture } from "./core.js";
import { hint, Img, later, page, playSound, wait } from "./page.js";
import { UniformsUtils } from "./programs.js";
import { lightAround } from "./surroundings.js";

const { vec } = $engine;

export class LoadingManager {
  constructor(onLoad, onProgress, onError) {
    Object.assign(this, { onStart: undefined, onLoad, onProgress, onError });
    this._loaded = this._all = 0;
    this._busy = false;
    this.itemStart = (url) => {
      this._all++;
      if (!this._busy) this.onStart?.(url, this._loaded, this._all);
      this._busy = true;
    };
    this.itemEnd = (url) => {
      this._loaded++;
      this.onProgress?.(url, this._loaded, this._all);
      if (this._loaded < this._all) return;
      this._busy = false;
      this.onLoad?.();
    };
    this.itemError = (url) => this.onError?.(url);
    this.resolveURL = (url) => this._change?.(url) ?? url;
  }
  setURLModifier(change) {
    this._change = change;
    return this;
  }
  addHandler() { return this; }
  removeHandler() { return this; }
  getHandler() { return null; }
}
export const DefaultLoadingManager = new LoadingManager();
export const Cache = { enabled: false, files: {}, add() {}, get() {}, remove() {}, clear() {} };

export class Loader {
  constructor(manager = DefaultLoadingManager) {
    Object.assign(this, { manager, path: "", resourcePath: "", crossOrigin: "anonymous" });
  }
  setPath(path) {
    this.path = path;
    return this;
  }
  setResourcePath(path) {
    this.resourcePath = path;
    return this;
  }
  setCrossOrigin() { return this; }
  setWithCredentials() { return this; }
  setRequestHeader() { return this; }
  loadAsync(url, onProgress) {
    return new Promise((done, failed) => void this.load(url, done, onProgress, failed));
  }
  /** Asks the engine until the file is there, then makes something of it. */
  _fetch(url, ask, make, onLoad, onError) {
    const address = this.manager.resolveURL(/^(?:[a-z]+:)?\/\//.test(url) || url[0] === "/" ? url : this.path + url);
    const { manager } = this;
    manager.itemStart(address);
    const fail = (problem) => {
      const error = problem instanceof Error ? problem : new Error(problem ?? `there is no file named \`${address}\` in the project`);
      if (onError) onError(error);
      else console.error(error.message);
      manager.itemError(address);
      manager.itemEnd(address);
    };
    wait(ask(address), (about) => {
      onLoad?.(make(about, address));
      manager.itemEnd(address);
    }, fail);
  }
}

/** A picture of the project, as `texture.image`. */
function pictureOf(about) {
  const image = new Img(about.width, about.height);
  Object.assign(image, { file: about.name, complete: true, naturalWidth: about.width, naturalHeight: about.height });
  return image;
}

export class ImageLoader extends Loader {
  load(url, onLoad, _, onError) {
    const image = new Img();
    this._fetch(url, (file) => ["image", { file }], (about) => Object.assign(image, pictureOf(about)), onLoad, onError);
    return image;
  }
}
export { ImageLoader as ImageBitmapLoader };

export class TextureLoader extends Loader {
  load(url, onLoad, _, onError) {
    const texture = new Texture();
    this._fetch(url, (file) => ["image", { file }], (about) => {
      texture.image = pictureOf(about);
      texture.needsUpdate = true;
      return texture;
    }, onLoad, onError);
    return texture;
  }
}

export class CubeTexture extends Texture {
  constructor(images = []) {
    super(images);
    this.isCubeTexture = true;
    this.flipY = false;
  }
}
export class CubeTextureLoader extends Loader {
  /** The sides in the order right, left, above, below, ahead, behind. */
  load(urls, onLoad, _, onError) {
    const texture = new CubeTexture([]);
    let missing = urls.length;
    urls.forEach((url, i) => {
      this._fetch(url, (file) => ["image", { file }], (about) => {
        texture.image[i] = pictureOf(about);
        if (--missing === 0) texture.needsUpdate = true;
        return texture;
      }, () => { if (missing === 0) onLoad?.(texture); }, onError);
    });
    return texture;
  }
}

export class FileLoader extends Loader {
  load(url, _, __, onError) {
    const error = new Error(`\`${url}\` cannot be read as text. Put its data into a .js file and import that`);
    if (onError) later(() => onError(error));
    else console.error(error.message);
  }
  setResponseType() { return this; }
  setMimeType() { return this; }
}

/** Pictures of light all around. Without such a file, it is neutral light. */
export class LightLoader extends Loader {
  load(url, onLoad) {
    const texture = new Texture();
    const done = (about) => {
      if (about) texture.image = pictureOf(about);
      texture.needsUpdate = true;
      onLoad?.(texture, {});
    };
    this._fetch(url, (file) => ["image", { file }], done, null, () => {
      hint(`\`${url}\` cannot be shown, so its place takes even light. The engine reads .png, .jpg and .webp`);
      texture._around = new Color(0.7, 0.72, 0.75);
      done(null);
    });
    return texture;
  }
  setDataType() { return this; }
}

/** How far away things are cannot be read by pages, so it stays empty. */
export class DepthTexture extends Texture {
  constructor(width, height) {
    super({ width, height });
    this.isDepthTexture = true;
    this.flipY = this.generateMipmaps = false;
  }
}
export class FramebufferTexture extends Texture {
  constructor(width, height) {
    super({ width, height });
    this.isFramebufferTexture = true;
    this.flipY = this.generateMipmaps = false;
  }
}

export class RenderTarget extends EventDispatcher {
  constructor(width = 1, height = 1, options = {}) {
    super();
    const { samples = 0, depthBuffer = true, stencilBuffer = false, depthTexture = null, count = 1, ...ways } = options;
    Object.assign(this, { width, height, depth: 1, isRenderTarget: true, samples, depthBuffer, stencilBuffer, depthTexture });
    this.scissorTest = false;
    this.texture = this._texture(ways);
    this.textures = [this.texture, ...Array.from({ length: count - 1 }, () => new Texture())];
    if (depthTexture) hint("a `depthTexture` stays empty: how far away things are cannot be read by pages");
    if (count > 1) hint("only the first texture of a render target is drawn");
  }
  _texture(ways) {
    const texture = new Texture({ width: this.width, height: this.height, depth: 1 });
    for (const name in ways) if (ways[name] !== undefined && name in texture) texture[name] = ways[name];
    if (!ways.minFilter) texture.minFilter = LinearFilter;
    return Object.assign(texture, { flipY: false, generateMipmaps: false, isRenderTargetTexture: true, _target: this });
  }
  setSize(width, height) {
    Object.assign(this, { width, height });
    Object.assign(this.texture.image, { width, height });
  }
  clone() { return new this.constructor().copy(this); }
  copy({ width, height, samples, texture }) {
    this.samples = samples;
    this.setSize(width, height);
    for (const name of ["magFilter", "minFilter", "wrapS", "wrapT", "format", "type", "colorSpace"]) this.texture[name] = texture[name];
    return this;
  }
  dispose() { this.dispatchEvent({ type: "dispose" }); }
}
export class WebGLRenderTarget extends RenderTarget {}
WebGLRenderTarget.prototype.isWebGLRenderTarget = true;
export class WebGLCubeRenderTarget extends RenderTarget {}
WebGLCubeRenderTarget.prototype.isWebGLCubeRenderTarget = true;
export class CubeCamera extends Object3D {
  constructor(near, far, renderTarget) {
    super();
    this.renderTarget = renderTarget;
  }
  update() { hint("a CubeCamera has no effect. Smooth things mirror the sky of the engine"); }
}

/** Bakes what a scene shows all around, if it can. `render.js` knows how. */
export const baking = { scene: null };

export class PMREMGenerator {
  fromScene(scene, blur = 0, near = 0.1, far = 100, { position } = {}) {
    const target = { texture: new Texture(), dispose() {} };
    target.texture._baked = baking.scene?.(scene, position);
    target.texture._around = scene._around ?? (scene.background?.isColor ? scene.background.clone() : new Color(0.6, 0.6, 0.6));
    if (!target.texture._baked) target.texture._rings = lightAround(scene);
    return target;
  }
  fromEquirectangular(texture) { return { texture, dispose() {} }; }
  fromCubemap(texture) { return { texture, dispose() {} }; }
  compileEquirectangularShader() {}
  compileCubemapShader() {}
  dispose() {}
}

// -------------------------------------------------------------------- shaders

// What pages leave out, as in three.js.
const USUAL_VERTEX = "void main() {\n  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);\n}";
const USUAL_FRAGMENT = "void main() {\n  gl_FragColor = vec4(1.0, 0.0, 0.0, 1.0);\n}";

export class ShaderMaterial extends Material {
  constructor(values) {
    super();
    Object.assign(this, {
      type: "ShaderMaterial", defines: {}, uniforms: {}, vertexShader: USUAL_VERTEX, fragmentShader: USUAL_FRAGMENT, extensions: {},
      lights: false, clipping: false, linewidth: 1, glslVersion: null, uniformsNeedUpdate: false, flatShading: false,
    });
    if (values) this.setValues(values);
  }
  copy(source) {
    super.copy(source);
    this.uniforms = UniformsUtils.clone(source.uniforms);
    this.defines = { ...source.defines };
    return this;
  }
}
ShaderMaterial.prototype.isShaderMaterial = true;
export class RawShaderMaterial extends ShaderMaterial {}
/** Only shows shadows, which all other surfaces do here as well. */
export class ShadowMaterial extends Material {
  constructor(values) {
    super();
    this.color = new Color(0x000000);
    this.setValues(values);
    this.transparent = true;
    this.visible = false;
    hint("a ShadowMaterial is not shown. Give the ground a usual material");
  }
}
export class Uniform {
  constructor(value) { this.value = value; }
  clone() { return new Uniform(this.value?.clone?.() ?? this.value); }
}

// ---------------------------------------------------------------------- sound

export class AudioListener extends Object3D {
  constructor() {
    super();
    this.type = "AudioListener";
    this._volume = 1;
  }
  get context() { return AudioContext.getContext(); }
  /** What pages connect to it themselves. Sounds of the project take another way. */
  getInput() {
    if (!this.gain) {
      this.gain = this.context.createGain();
      this.gain.connect(this.context.destination);
    }
    this.gain.gain.value = this._volume;
    return this.gain;
  }
  getMasterVolume() { return this._volume; }
  setMasterVolume(volume) {
    this._volume = volume;
    if (this.gain) this.gain.gain.value = volume;
    return this;
  }
}
/** The context that three.js itself uses. Made when a page asks for it. */
let shared = null;
export const AudioContext = {
  getContext() {
    if (!shared || shared.state === "closed") shared = new page.names.AudioContext();
    return shared;
  },
  setContext(context) { shared = context; },
};

/** Sounds are not loaded into scripts. The engine plays them by their name. */
export class AudioLoader extends Loader {
  load(url, onLoad) {
    const address = this.path + url;
    this.manager.itemStart(address);
    later(() => {
      onLoad?.({ file: address, duration: 0 });
      this.manager.itemEnd(address);
    });
  }
}
export class Audio extends Object3D {
  constructor(listener) {
    super();
    Object.assign(this, { type: "Audio", listener, buffer: null, autoplay: false, loop: false, playbackRate: 1, isPlaying: false });
  }
  setBuffer(buffer) {
    this.buffer = buffer;
    if (this.autoplay) this.play();
    return this;
  }
  play() {
    if (!this.buffer) return console.warn("this Audio has no sound yet. Call setBuffer first");
    this.isPlaying = this.loop;
    later(() => playSound(this.buffer.file, { volume: this._loud(), pitch: this.playbackRate, loop: this.loop, position: this._place() }));
    return this;
  }
  _loud() { return this._share * (this.listener?._volume ?? 1); }
  get _share() { return this._level ?? 1; }
  _place() { return undefined; }
  stop() {
    if (this.isPlaying) later(() => $engine.api.audio.music(null, { fade: 0.2 }));
    this.isPlaying = false;
    return this;
  }
  pause() { return this.stop(); }
  getLoop() { return this.loop; }
  setLoop(loop) {
    this.loop = loop;
    return this;
  }
  getVolume() { return this._share; }
  setVolume(volume) {
    this._level = volume;
    return this;
  }
  setPlaybackRate(rate) {
    this.playbackRate = rate;
    return this;
  }
  setDetune() { return this; }
  connect() { return this; }
  disconnect() { return this; }
}
export class PositionalAudio extends Audio {
  constructor(listener) {
    super(listener);
    this._near = 1;
  }
  _place() {
    const at = this.getWorldPosition(new Vector3());
    return vec(at.x, at.y, at.z);
  }
  setRefDistance() { return this; }
  setRolloffFactor() { return this; }
  setMaxDistance() { return this; }
  setDistanceModel() { return this; }
  setDirectionalCone() { return this; }
}
export class AudioAnalyser {
  constructor() { this.data = new Uint8Array(32); }
  getFrequencyData() { return this.data; }
  getAverageFrequency() { return 0; }
}

