// Movements: keys over time, clips, and what plays them.
import { Quaternion } from "./math.js";
import {
  EventDispatcher, InterpolateDiscrete, InterpolateLinear, InterpolateSmooth, LoopOnce, LoopPingPong, LoopRepeat,
} from "./core.js";

export const [NormalAnimationBlendMode, AdditiveAnimationBlendMode] = [2500, 2501];

const [a, b] = [new Quaternion(), new Quaternion()];

export class KeyframeTrack {
  constructor(name, times, values, interpolation) {
    this.name = name;
    this.times = Float32Array.from(times);
    this.values = this.ValueTypeName === "string" || this.ValueTypeName === "bool" ? [...values] : Float32Array.from(values);
    this._way = interpolation ?? (this.ValueTypeName === "string" || this.ValueTypeName === "bool" ? InterpolateDiscrete : InterpolateLinear);
    this._last = 0;
  }
  getInterpolation() { return this._way; }
  setInterpolation(way) {
    this._way = way;
    return this;
  }
  getValueSize() { return this.values.length / this.times.length; }
  clone() { return new this.constructor(this.name, this.times, this.values, this._way); }
  shift(by) {
    this.times = this.times.map((time) => time + by);
    return this;
  }
  scale(by) {
    this.times = this.times.map((time) => time * by);
    return this;
  }
  /** Writes the value at a time into a list. */
  _at(time, to) {
    const { times, values } = this;
    const smooth = this._way === 3;
    const count = times.length;
    const size = values.length / count / (smooth ? 3 : 1);
    const from = (key) => (smooth ? (key * 3 + 1) * size : key * size);
    // Most of the time it is where it was, or one farther.
    let last = this._last < count && times[this._last] <= time ? this._last : 0;
    while (last + 1 < count && times[last + 1] <= time) last++;
    this._last = last;
    const next = last + 1;
    if (next === count || time <= times[0] || this._way === InterpolateDiscrete) {
      for (let i = 0; i < size; i++) to[i] = values[from(last) + i];
      return to;
    }
    const span = times[next] - times[last];
    const t = (time - times[last]) / span;
    if (smooth || (this._way === InterpolateSmooth && !this.isQuaternion)) {
      const [t2, t3] = [t * t, t * t * t];
      const [before, after] = [Math.max(0, last - 1), Math.min(count - 1, next + 1)];
      for (let i = 0; i < size; i++) {
        const [p, q] = [values[from(last) + i], values[from(next) + i]];
        const leave = smooth ? values[(last * 3 + 2) * size + i] * span
          : ((q - values[from(before) + i]) / (times[next] - times[before])) * span;
        const arrive = smooth ? values[next * 3 * size + i] * span
          : ((values[from(after) + i] - p) / (times[after] - times[last])) * span;
        to[i] = p * (2 * t3 - 3 * t2 + 1) + leave * (t3 - 2 * t2 + t) + q * (3 * t2 - 2 * t3) + arrive * (t3 - t2);
      }
      return to;
    }
    if (this.isQuaternion) {
      a.fromArray(values, last * 4).slerp(b.fromArray(values, next * 4), t).toArray(to);
      return to;
    }
    for (let i = 0; i < size; i++) to[i] = values[last * size + i] * (1 - t) + values[next * size + i] * t;
    return to;
  }
}
const track = (type, quaternion = false) => {
  const Made = class extends KeyframeTrack {};
  Made.prototype.ValueTypeName = type;
  Made.prototype.isQuaternion = quaternion;
  return Made;
};
KeyframeTrack.prototype.ValueTypeName = "number";
export const NumberKeyframeTrack = track("number");
export const VectorKeyframeTrack = track("vector");
export const ColorKeyframeTrack = track("color");
export const QuaternionKeyframeTrack = track("quaternion", true);
export const BooleanKeyframeTrack = track("bool");
export const StringKeyframeTrack = track("string");

let clips = 0;
export class AnimationClip {
  constructor(name = "", duration = -1, tracks = [], blendMode = NormalAnimationBlendMode) {
    this.uuid = `clip ${++clips}`;
    Object.assign(this, { name, duration, tracks, blendMode });
    if (duration < 0) this.resetDuration();
  }
  static findByName(from, name) {
    const list = Array.isArray(from) ? from : from.geometry?.animations ?? from.animations;
    return list.find((clip) => clip.name === name) ?? null;
  }
  resetDuration() {
    this.duration = Math.max(0, ...this.tracks.map((track) => track.times.at(-1)));
    return this;
  }
  clone() { return new AnimationClip(this.name, this.duration, this.tracks.map((track) => track.clone()), this.blendMode); }
}

export const AnimationUtils = {
  subclip(source, name, startFrame, endFrame, fps = 30) {
    const clip = source.clone();
    clip.name = name;
    const [start, end] = [startFrame / fps, endFrame / fps];
    clip.tracks = clip.tracks.flatMap((track) => {
      const size = track.getValueSize();
      const kept = [...track.times.keys()].filter((i) => track.times[i] >= start && track.times[i] < end);
      if (!kept.length) return [];
      const values = kept.flatMap((i) => [...track.values.slice(i * size, (i + 1) * size)]);
      return [new track.constructor(track.name, kept.map((i) => track.times[i] - start), values, track.getInterpolation())];
    });
    return clip.resetDuration();
  },
  makeClipAdditive(clip, referenceFrame = 0, reference = clip, fps = 30) {
    for (const track of clip.tracks) {
      const base = reference.tracks.find((other) => other.name === track.name);
      if (!base || track.ValueTypeName === "string" || track.ValueTypeName === "bool") continue;
      const from = base._at(referenceFrame / fps, []);
      const size = track.getValueSize();
      for (let i = 0; i < track.values.length; i += size) {
        if (track.isQuaternion) a.fromArray(from).conjugate().multiply(b.fromArray(track.values, i)).toArray(track.values, i);
        else for (let k = 0; k < size; k++) track.values[i + k] -= from[k];
      }
    }
    clip.blendMode = AdditiveAnimationBlendMode;
    return clip;
  },
};

/** What "arm.position", ".scale[x]" or ".material.opacity" means. */
function find(root, path) {
  const match = /^(?:(.*?)\.)?(?:bones\[(.+?)\]\.)?(position|quaternion|rotation|scale|visible|material|[\w]+)((?:[.[].*)?)$/.exec(path);
  // Names can contain points, so the part after the last known one counts.
  const known = path.match(/^(.*)\.(position|quaternion|rotation|scale|visible|morphTargetInfluences|material\..+|intensity|color)(\[.*\])?$/);
  const [name, rest] = known ? [known[1], known[2] + (known[3] ?? "")] : [match?.[1] ?? "", path.slice((match?.[1]?.length ?? -1) + 1)];
  const label = /bones\[(.+?)\]/.exec(name)?.[1] ?? name.split("/").at(-1);
  const object = !label || label === root.name || label === root.uuid ? root
    : root.getObjectByName?.(label) ?? root.skeleton?.getBoneByName(label);
  if (!object) return null;
  const steps = rest.split(/[.[\]]+/).filter(Boolean);
  let owner = object;
  while (steps.length > 1 && owner?.[steps[0]] !== undefined && typeof owner[steps[0]] === "object") owner = owner[steps.shift()];
  const key = steps[0];
  const target = owner?.[key];
  if (target === undefined) return null;
  if (typeof target === "object" && target?.fromArray) {
    return { target, quaternion: target.isQuaternion === true, read: () => target.toArray(), write: (values) => void target.fromArray(values) };
  }
  return { target: owner, read: () => [owner[key]], write: ([value]) => void (owner[key] = typeof target === "boolean" ? !!value : value) };
}

export class AnimationMixer extends EventDispatcher {
  constructor(root) {
    super();
    this._root = root;
    this.time = 0;
    this.timeScale = 1;
    this._actions = [];
    this._places = new Map();
  }
  getRoot() { return this._root; }
  clipAction(clip, root = this._root, blendMode) {
    if (typeof clip === "string") clip = AnimationClip.findByName(root, clip);
    if (!clip) return null;
    const known = this._actions.find((action) => action._clip === clip && action._localRoot === root);
    if (known) return known;
    const action = new AnimationAction(this, clip, root, blendMode ?? clip.blendMode);
    this._actions.push(action);
    return action;
  }
  existingAction(clip, root = this._root) {
    return this._actions.find((action) => (action._clip === clip || action._clip.name === clip) && action._localRoot === root) ?? null;
  }
  stopAllAction() {
    this._actions.forEach((action) => action.stop());
    return this;
  }
  setTime(time) {
    this.time = 0;
    this._actions.forEach((action) => (action.time = 0));
    return this.update(time);
  }
  /** What moves, with the value it had before. The same for all actions. */
  _place(root, name) {
    const key = `${root.uuid}/${name}`;
    let place = this._places.get(key);
    if (place === undefined) {
      place = find(root, name);
      if (place) place.first = place.read();
      this._places.set(key, place);
    }
    return place;
  }
  update(delta) {
    delta *= this.timeScale;
    this.time += delta;
    const sums = new Map();
    const value = [];
    for (const action of this._actions) {
      if (!action._active) continue;
      const time = action._advance(delta);
      const weight = action._effectiveWeight;
      if (weight <= 0 || !action._active) continue;
      const more = action.blendMode === AdditiveAnimationBlendMode;
      action._clip.tracks.forEach((track, i) => {
        const place = action._bound(i);
        if (!place) return;
        track._at(time, value);
        value.length = place.first.length;
        let sum = sums.get(place);
        if (!sum) sums.set(place, (sum = { weight: 0, values: null, more: [] }));
        if (more) sum.more.push([[...value], weight]);
        else if (!sum.values) [sum.values, sum.weight] = [[...value], weight];
        else {
          sum.weight += weight;
          mix(place, sum.values, value, weight / sum.weight);
        }
      });
    }
    for (const [place, sum] of sums) {
      const values = sum.values ?? [...place.first];
      // What is missing to a full weight comes from where it was before.
      if (sum.values && sum.weight < 1) mix(place, values, place.first, 1 - sum.weight);
      for (const [extra, weight] of sum.more) {
        if (place.quaternion) {
          a.identity().slerp(b.fromArray(extra), weight);
          b.fromArray(values).multiply(a).toArray(values);
        } else extra.forEach((part, i) => (values[i] += part * weight));
      }
      place.write(values);
      place.moved = true;
    }
    // What nothing moves any more goes back.
    for (const place of this._places.values()) {
      if (place?.moved && !sums.has(place)) {
        place.write(place.first);
        place.moved = false;
      }
    }
    return this;
  }
  uncacheClip(clip) { this._actions = this._actions.filter((action) => action._clip !== clip); }
  uncacheRoot(root) { this._actions = this._actions.filter((action) => action._localRoot !== root); }
  uncacheAction(clip, root = this._root) {
    this._actions = this._actions.filter((action) => action._clip !== clip || action._localRoot !== root);
  }
}
function mix(place, to, from, part) {
  if (place.quaternion) a.fromArray(to).slerp(b.fromArray(from), part).toArray(to);
  else if (typeof to[0] !== "number") to[0] = part >= 0.5 ? from[0] : to[0];
  else for (let i = 0; i < to.length; i++) to[i] += (from[i] - to[i]) * part;
}

export class AnimationAction {
  constructor(mixer, clip, root = null, blendMode = clip.blendMode) {
    Object.assign(this, {
      _mixer: mixer, _clip: clip, _localRoot: root, blendMode, loop: LoopRepeat, repetitions: Infinity, paused: false,
      enabled: true, clampWhenFinished: false, timeScale: 1, weight: 1, time: 0, zeroSlopeAtStart: true, zeroSlopeAtEnd: true,
      _active: false, _loops: -1, _start: null, _effectiveWeight: 1, _effectiveTimeScale: 1, _fade: null, _warp: null, _bounds: [],
    });
  }
  _bound(i) { return (this._bounds[i] ??= this._mixer._place(this._localRoot, this._clip.tracks[i].name)); }
  play() {
    this._active = true;
    return this;
  }
  stop() {
    this._active = false;
    return this.reset();
  }
  reset() {
    Object.assign(this, { paused: false, enabled: true, time: 0, _loops: -1, _start: null });
    return this.stopFading().stopWarping();
  }
  isRunning() { return this.enabled && !this.paused && this.timeScale !== 0 && this._start === null && this._active; }
  isScheduled() { return this._active; }
  startAt(time) {
    this._start = time;
    return this;
  }
  setLoop(mode, repetitions = Infinity) {
    this.loop = mode;
    this.repetitions = repetitions;
    return this;
  }
  setEffectiveWeight(weight) {
    this.weight = weight;
    this._effectiveWeight = this.enabled ? weight : 0;
    return this.stopFading();
  }
  getEffectiveWeight() { return this._effectiveWeight; }
  _fadeTo(seconds, from, to) {
    this._fade = { from, to, start: this._mixer.time, seconds };
    return this;
  }
  fadeIn(seconds) { return this._fadeTo(seconds, 0, 1); }
  fadeOut(seconds) { return this._fadeTo(seconds, 1, 0); }
  crossFadeFrom(other, seconds, warp = false) {
    other.fadeOut(seconds);
    this.fadeIn(seconds);
    if (warp) {
      const [own, before] = [this._clip.duration, other._clip.duration];
      other.warp(1, before / own, seconds);
      this.warp(own / before, 1, seconds);
    }
    return this;
  }
  crossFadeTo(other, seconds, warp) {
    other.crossFadeFrom(this, seconds, warp);
    return this;
  }
  stopFading() {
    this._fade = null;
    return this;
  }
  setEffectiveTimeScale(scale) {
    this.timeScale = scale;
    return this.stopWarping();
  }
  getEffectiveTimeScale() { return this._effectiveTimeScale; }
  setDuration(seconds) {
    this.timeScale = this._clip.duration / seconds;
    return this.stopWarping();
  }
  syncWith(action) {
    this.time = action.time;
    this.timeScale = action.timeScale;
    return this.stopWarping();
  }
  halt(seconds) { return this.warp(this._effectiveTimeScale, 0, seconds); }
  warp(from, to, seconds) {
    this._warp = { from, to, start: this._mixer.time, seconds };
    return this;
  }
  stopWarping() {
    this._warp = null;
    return this;
  }
  getMixer() { return this._mixer; }
  getClip() { return this._clip; }
  getRoot() { return this._localRoot ?? this._mixer._root; }
  /** Goes on by some time, and tells where in the clip that is. */
  _advance(delta) {
    const now = this._mixer.time;
    if (this._start !== null) {
      const over = (now - this._start) * Math.sign(this.timeScale || 1);
      if (over < 0) delta = 0;
      else [this._start, delta] = [null, Math.min(delta, over)];
    }
    const part = ({ from, to, start, seconds }) => {
      const t = seconds > 0 ? Math.min(1, (now - start) / seconds) : 1;
      return [from + (to - from) * t, t === 1];
    };
    this._effectiveWeight = this.enabled ? this.weight : 0;
    if (this._fade && this.enabled) {
      const [share, over] = part(this._fade);
      this._effectiveWeight *= share;
      if (over) {
        if (share === 0) this.enabled = false;
        this._fade = null;
      }
    }
    this._effectiveTimeScale = this.paused ? 0 : this.timeScale;
    if (this._warp && !this.paused) {
      const [scale, over] = part(this._warp);
      this._effectiveTimeScale = this.timeScale * scale;
      if (over) {
        if (scale === 0) this.paused = true;
        else this.timeScale = this._effectiveTimeScale;
        this._warp = null;
      }
    }
    return this._loop(delta * this._effectiveTimeScale);
  }
  _loop(step) {
    const { duration } = this._clip;
    const back = this.loop === LoopPingPong;
    const mirrored = (time) => (back && (this._loops & 1) === 1 ? duration - time : time);
    if (step === 0) return this._loops === -1 ? this.time : mirrored(this.time);
    if (this._loops === -1) this._loops = 0;
    let time = this.time + step;
    if (time >= 0 && time < duration) {
      this.time = time;
      return mirrored(time);
    }
    const loops = this.loop === LoopOnce || duration === 0 ? 0 : Math.floor(time / duration);
    const left = this.repetitions - this._loops - Math.abs(loops);
    if (this.loop === LoopOnce || duration === 0 || left <= 0) {
      this.time = step > 0 ? duration : 0;
      if (this.clampWhenFinished) this.paused = true;
      else this.enabled = false;
      this._mixer.dispatchEvent({ type: "finished", action: this, direction: step > 0 ? 1 : -1 });
      return mirrored(this.time);
    }
    time -= duration * loops;
    this._loops += Math.abs(loops);
    this.time = time;
    this._mixer.dispatchEvent({ type: "loop", action: this, loopDelta: loops });
    return mirrored(time);
  }
}

