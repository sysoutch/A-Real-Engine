// The connection to the engine on computers, whose other half is
// `src/csharp/native.rs`: both use the same memory.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;
using System.Runtime.InteropServices;
using System.Runtime.Loader;
using System.Text;

namespace RealEngine.Internal;

/// <summary><see cref="Data"/> as both sides see it in memory.</summary>
[StructLayout(LayoutKind.Sequential)]
public struct Raw
{
    public int Kind;
    public int Length;
    public ulong A;
    public ulong B;
}

/// <summary>Memory for one call. What is in it stays valid until the next one.</summary>
unsafe class Arena
{
    const int Size = 1 << 16;
    readonly List<(IntPtr Start, int Size)> blocks = [];
    int block, used;

    public void Clear() => block = used = 0;

    byte* Take(int size)
    {
        size = (size + 7) & ~7;
        while (true)
        {
            if (block == blocks.Count)
            {
                var length = Math.Max(size, Size);
                blocks.Add(((IntPtr)NativeMemory.Alloc((nuint)length), length));
            }
            var (start, room) = blocks[block];
            if (used + size <= room)
            {
                used += size;
                return (byte*)start + used - size;
            }
            block++;
            used = 0;
        }
    }

    public Raw* Array(int count) => (Raw*)Take(Math.Max(count, 1) * sizeof(Raw));

    public Raw Write(Data data)
    {
        var raw = new Raw { Kind = (int)data.Kind };
        switch (data.Kind)
        {
            case Data.Kinds.Bool or Data.Kinds.Number:
                raw.A = BitConverter.DoubleToUInt64Bits(data.Value);
                break;
            case Data.Kinds.Text:
                var text = (string)data.Inner;
                raw.Length = Encoding.UTF8.GetByteCount(text);
                var bytes = Take(raw.Length);
                Encoding.UTF8.GetBytes(text, new Span<byte>(bytes, raw.Length));
                raw.A = (ulong)bytes;
                break;
            case Data.Kinds.Vector:
                var place = data.Place;
                raw.A = BitConverter.SingleToUInt32Bits(place.X) | (ulong)BitConverter.SingleToUInt32Bits(place.Y) << 32;
                raw.B = BitConverter.SingleToUInt32Bits(place.Z);
                break;
            case Data.Kinds.Entity:
                raw.A = ((Entity)data.Inner).Id;
                break;
            case Data.Kinds.List:
                var list = data.List;
                var items = Array(list.Count);
                for (var i = 0; i < list.Count; i++)
                    items[i] = Write(list[i]);
                (raw.Length, raw.A) = (list.Count, (ulong)items);
                break;
            case Data.Kinds.Map:
                var map = data.Map;
                var pairs = Array(map.Count * 2);
                var next = 0;
                foreach (var (key, value) in map)
                {
                    pairs[next++] = Write(key);
                    pairs[next++] = Write(value);
                }
                (raw.Length, raw.A) = (map.Count, (ulong)pairs);
                break;
        }
        return raw;
    }

    public static Data Read(in Raw raw)
    {
        switch ((Data.Kinds)raw.Kind)
        {
            case Data.Kinds.Bool: return raw.A != 0;
            case Data.Kinds.Number: return BitConverter.UInt64BitsToDouble(raw.A);
            case Data.Kinds.Text: return Encoding.UTF8.GetString((byte*)raw.A, raw.Length);
            case Data.Kinds.Vector:
                return new Vector(
                    BitConverter.UInt32BitsToSingle((uint)raw.A),
                    BitConverter.UInt32BitsToSingle((uint)(raw.A >> 32)),
                    BitConverter.UInt32BitsToSingle((uint)raw.B));
            case Data.Kinds.Entity: return new Entity(raw.A);
            case Data.Kinds.List:
                var list = new List<Data>(raw.Length);
                for (var i = 0; i < raw.Length; i++)
                    list.Add(Read(((Raw*)raw.A)[i]));
                return list;
            case Data.Kinds.Map:
                var map = new Dictionary<string, Data>(raw.Length);
                for (var i = 0; i < raw.Length; i++)
                    map[Read(((Raw*)raw.A)[i * 2]).Text] = Read(((Raw*)raw.A)[i * 2 + 1]);
                return map;
            default: return default;
        }
    }
}

/// <summary>The compiled scripts of a game. They can be thrown away when a new version is there.</summary>
class Scripts() : AssemblyLoadContext("scripts", isCollectible: true)
{
    protected override Assembly Load(AssemblyName name) =>
        name.Name == typeof(Host).Assembly.GetName().Name ? typeof(Host).Assembly : null;
}

public sealed unsafe partial class Host
{
    [ThreadStatic] static Arena arena;

    delegate* unmanaged<int, Raw*, int, Raw*, int> engine;

    partial void Connect(Data function) =>
        engine = (delegate* unmanaged<int, Raw*, int, Raw*, int>)(IntPtr)function.Entity.Id;

    /// <summary>Everything the engine asks for. Returns 0 if the answer is a problem.</summary>
    [UnmanagedCallersOnly]
    public static int Enter(long id, int op, Raw* args, int count, Raw* answer)
    {
        arena ??= new Arena();
        var before = current;
        try
        {
            var values = new Data[count];
            for (var i = 0; i < count; i++)
                values[i] = Arena.Read(args[i]);
            var result = Do(id, (Op)op, values);
            arena.Clear();
            *answer = arena.Write(result);
            return 1;
        }
        catch (Exception problem)
        {
            arena.Clear();
            *answer = arena.Write(Describe(problem));
            return 0;
        }
        finally
        {
            current = before;
        }
    }

    bool Ask(int op, out Data answer, params ReadOnlySpan<Data> values)
    {
        arena.Clear();
        var args = arena.Array(values.Length);
        for (var i = 0; i < values.Length; i++)
            args[i] = arena.Write(values[i]);
        Raw result = default;
        var good = engine(op, args, values.Length, &result) != 0;
        answer = Arena.Read(result);
        return good;
    }

    static (AssemblyLoadContext, Assembly) Open(string path)
    {
        var scripts = new Scripts();
        using var stream = new MemoryStream(File.ReadAllBytes(path));
        return (scripts, scripts.LoadFromStream(stream));
    }
}

/// <summary>Finds out what a game for browsers has to bring along.</summary>
static class Libraries
{
    // A large one that brings others along, and the only part of the engine that uses it.
    const string Json = "System.Text.Json", JsonUser = "JsonUtility";

    /// <summary>The names of all libraries in a folder that some files use, also through others.</summary>
    public static Data Needed(string folder, IEnumerable<string> files)
    {
        var needed = new SortedSet<string>(StringComparer.Ordinal);
        var open = new Queue<string>(files);
        var engine = typeof(Libraries).Assembly.GetName().Name;
        var usesJson = open.Any(file => Uses(file, JsonUser));
        while (open.TryDequeue(out var file))
        {
            using var stream = File.OpenRead(file);
            using var library = new PEReader(stream);
            var data = library.GetMetadataReader();
            foreach (var one in data.AssemblyReferences)
            {
                var name = data.GetString(data.GetAssemblyReference(one).Name);
                if (name == Json && !usesJson && Path.GetFileNameWithoutExtension(file) == engine)
                    continue;
                var path = Path.Combine(folder, name + ".dll");
                if (File.Exists(path) && needed.Add(name))
                    open.Enqueue(path);
            }
        }
        return needed.Select(name => (Data)name).ToList();
    }

    /// <summary>Whether a file uses a type of another library.</summary>
    static bool Uses(string file, string type)
    {
        using var stream = File.OpenRead(file);
        using var library = new PEReader(stream);
        var data = library.GetMetadataReader();
        return data.TypeReferences.Any(one => data.GetString(data.GetTypeReference(one).Name) == type);
    }
}
