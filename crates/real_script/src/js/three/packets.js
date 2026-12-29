// Messages between a page and its workers on computers, which share nothing.
// As in browsers, whoever gets one has a copy: lists, objects, maps, dates and
// bytes, also when they lead to themselves. Each is text, and all bytes in one row.

/** What stands for each kind. Numbers, text, true, false and null stand for themselves. */
const [LIST, OBJECT, MAP, SET, NOTHING, NUMBER, LARGE, DATE, PATTERN, MISTAKE, BYTES, VIEW, AGAIN] = Array(13).keys();
const VIEWS = Object.fromEntries([
  Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array,
  BigInt64Array, BigUint64Array, DataView,
].map((View) => [View.name, View]));

const refuse = (what) => { throw Object.assign(new Error(`${what} cannot be sent to or from a worker`), { name: "DataCloneError" }); };

export function write(value) {
  const seen = new Map(), buffers = [];
  let size = 0;
  const one = (value) => {
    switch (typeof value) {
      case "string": case "boolean": return value;
      case "undefined": return [NOTHING];
      case "number": return Number.isFinite(value) && !Object.is(value, -0) ? value : [NUMBER, Object.is(value, -0) ? "-0" : String(value)];
      case "bigint": return [LARGE, String(value)];
      case "object": break;
      default: return refuse(`a ${typeof value}`);
    }
    if (value === null) return null;
    if (seen.has(value)) return [AGAIN, seen.get(value)];
    seen.set(value, seen.size);
    if (Array.isArray(value)) return [LIST, ...Array.from(value, one)];
    if (value instanceof ArrayBuffer) {
      const bytes = new Uint8Array(value), at = size;
      buffers.push(bytes);
      size += bytes.length;
      return [BYTES, at, bytes.length];
    }
    if (ArrayBuffer.isView(value)) {
      const count = value instanceof DataView ? value.byteLength : value.length;
      return [VIEW, Object.prototype.toString.call(value).slice(8, -1), one(value.buffer), value.byteOffset, count];
    }
    if (value instanceof Date) return [DATE, value.getTime()];
    if (value instanceof RegExp) return [PATTERN, value.source, value.flags];
    if (value instanceof Error) return [MISTAKE, value.name, value.message];
    if (value instanceof Map) return [MAP, ...[...value].flatMap(([key, inner]) => [one(key), one(inner)])];
    if (value instanceof Set) return [SET, ...[...value].map(one)];
    if (typeof value.getContext === "function") return refuse("a canvas, but its `getImageData(…).data`,");
    return [OBJECT, ...Object.entries(value).flatMap(([name, inner]) => [name, one(inner)])];
  };
  const text = JSON.stringify(one(value));
  // Always a copy: the page may change its own right after this, or give it away.
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const buffer of buffers) {
    bytes.set(buffer, at);
    at += buffer.length;
  }
  return { text, bytes };
}

export function read(text, bytes) {
  const all = [];
  const known = (value) => {
    all.push(value);
    return value;
  };
  const one = (value) => {
    if (!Array.isArray(value)) return value;
    const [kind, first, second, third, fourth] = value;
    switch (kind) {
      case LIST: {
        const list = known([]);
        for (let i = 1; i < value.length; i++) list.push(one(value[i]));
        return list;
      }
      case OBJECT: {
        const object = known({});
        for (let i = 1; i < value.length; i += 2) {
          Object.defineProperty(object, value[i], { value: one(value[i + 1]), writable: true, enumerable: true, configurable: true });
        }
        return object;
      }
      case MAP: {
        const map = known(new Map());
        for (let i = 1; i < value.length; i += 2) map.set(one(value[i]), one(value[i + 1]));
        return map;
      }
      case SET: {
        const set = known(new Set());
        for (let i = 1; i < value.length; i++) set.add(one(value[i]));
        return set;
      }
      case NOTHING: return undefined;
      case NUMBER: return Number(first);
      case LARGE: return BigInt(first);
      case DATE: return known(new Date(first));
      case PATTERN: return known(new RegExp(first, second));
      case MISTAKE: return known(Object.assign(new Error(second), { name: first }));
      case BYTES: return known(second === bytes.buffer.byteLength ? bytes.buffer : bytes.slice(first, first + second).buffer);
      case VIEW: {
        const place = all.push(null) - 1;
        return (all[place] = new VIEWS[first](one(second), third, fourth));
      }
      default: return all[first];
    }
  };
  return one(JSON.parse(text));
}

/** What a page gives away is empty for itself afterwards. */
export function giveAway(options) {
  const all = Array.isArray(options) ? options : options?.transfer ?? [];
  for (const one of all) if (one instanceof ArrayBuffer) one.transfer?.();
}
