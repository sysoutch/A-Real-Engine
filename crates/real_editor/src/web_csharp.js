// Starts .NET for a game with C# scripts, before the game itself starts. .NET
// and the engine have a memory each, so what they tell each other is copied
// here. The other halves are `browser.rs` and `Browser.cs` in `real_script`.

const inflate = async (bytes, length) => {
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const all = new Uint8Array(await new Response(stream).arrayBuffer());
  if (all.length !== length) throw new Error("The C# scripts are damaged. Upload the whole folder again.");
  return all;
};

/** The files in a pack, by name. How it is made is described in `pack.rs`. */
const unpack = async (pack) => {
  const view = new DataView(pack.buffer, pack.byteOffset, pack.byteLength);
  const text = new TextDecoder();
  let at = 12;
  const small = () => pack[at++];
  const number = () => view.getUint32((at += 4) - 4, true);
  const large = () => Number(view.getBigUint64((at += 8) - 8, true));
  const take = (length) => pack.subarray(at, (at += length));
  const contents = [];
  for (let left = number(); left > 0; left--) {
    const compressed = small() === 1;
    const [length, here] = [large(), large()];
    const bytes = take(here);
    contents.push(compressed ? inflate(bytes, length) : bytes);
  }
  const files = new Map();
  for (let left = number(); left > 0; left--) {
    small();
    const name = text.decode(take(number()));
    files.set(name, await contents[number()]);
  }
  return files;
};

/** `program` and `pack` are the bytes of `dotnet.native.wasm` and `scripts.pack`. */
export async function start(program, pack, version) {
  const files = await unpack(pack);
  const { dotnet } = await import("./dotnet.js" + version);
  const libraries = [...files.keys()].map((name) => ({ name, virtualPath: name }));
  // .NET needs these two before all others.
  const first = ["System.Private.CoreLib.dll", "System.Runtime.InteropServices.JavaScript.dll"];
  const isFirst = ({ name }) => first.includes(name);
  const runtime = await dotnet
    .withConfig({
      mainAssemblyName: "RealEngine.dll",
      globalizationMode: "invariant",
      disableIntegrityCheck: true,
      resources: {
        jsModuleNative: [{ name: "dotnet.native.js" }],
        jsModuleRuntime: [{ name: "dotnet.runtime.js" }],
        wasmNative: [{ name: "dotnet.native.wasm" }],
        coreAssembly: libraries.filter(isFirst),
        assembly: libraries.filter((one) => !isFirst(one)),
      },
      runtimeConfig: { runtimeOptions: { configProperties: { "System.Globalization.Invariant": true } } },
    })
    .withResourceLoader((type, name) => {
      if (type === "dotnetjs") return new URL(name + version, import.meta.url).href;
      const [bytes, kind] = type === "dotnetwasm" ? [program, "application/wasm"] : [files.get(name), "application/octet-stream"];
      return Promise.resolve(new Response(bytes, { headers: { "Content-Type": kind } }));
    })
    .create();

  const ways = { answer: undefined };
  let csharp;
  // Memory can move when it grows, so it is looked up each time.
  const give = (bytes) => {
    const start = csharp.Room(bytes.length);
    runtime.localHeapViewU8().set(bytes, start);
  };
  const said = (length) => {
    const start = csharp.Said();
    return runtime.localHeapViewU8().subarray(start, start + length);
  };
  runtime.setModuleImports("engine", {
    ask(op, count, length) {
      const answer = ways.answer(op, count, said(length));
      const good = answer[0];
      give(answer.subarray(1));
      return good;
    },
  });
  csharp = (await runtime.getAssemblyExports("RealEngine.dll")).RealEngine.Internal.Bridge;
  ways.enter = (world, op, count, bytes) => {
    give(bytes);
    const length = csharp.Enter(world, op, count);
    const words = said(Math.abs(length));
    const answer = new Uint8Array(words.length + 1);
    answer[0] = length >= 0 ? 1 : 0;
    answer.set(words, 1);
    return answer;
  };
  globalThis.realCsharp = ways;
}
