// The connection to the engine in browsers, whose other half is
// `src/csharp/browser.rs`. There, .NET and the engine have a memory each. What
// they tell each other is written into bytes, which `web_csharp.js` copies.
using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.JavaScript;
using System.Runtime.Loader;
using System.Text;

namespace RealEngine.Internal;

/// <summary>Values in a row, in memory that does not move.</summary>
sealed unsafe class Bytes
{
    const int First = 1 << 16;

    public byte* Start { get; private set; } = (byte*)NativeMemory.Alloc(First);
    public int Length { get; private set; }
    int size = First, next;

    /// <summary>Room for something new. What was in it is gone.</summary>
    public void Clear(int room = 0)
    {
        Length = next = 0;
        Grow(room);
    }

    void Grow(int room)
    {
        if (room <= size)
            return;
        size = Math.Max(room, size * 2);
        Start = (byte*)NativeMemory.Realloc(Start, (nuint)size);
    }

    Span<byte> Add(int length)
    {
        Grow(Length + length);
        Length += length;
        return new(Start + Length - length, length);
    }

    Span<byte> Take(int length)
    {
        next += length;
        return new(Start + next - length, length);
    }

    void Write(int number) => BinaryPrimitives.WriteInt32LittleEndian(Add(4), number);

    void Write(string text)
    {
        var length = Encoding.UTF8.GetByteCount(text);
        Write(length);
        Encoding.UTF8.GetBytes(text, Add(length));
    }

    public void Write(Data data)
    {
        Add(1)[0] = (byte)data.Kind;
        switch (data.Kind)
        {
            case Data.Kinds.Bool:
                Add(1)[0] = data.Value != 0 ? (byte)1 : (byte)0;
                break;
            case Data.Kinds.Number:
                BinaryPrimitives.WriteDoubleLittleEndian(Add(8), data.Value);
                break;
            case Data.Kinds.Text:
                Write((string)data.Inner);
                break;
            case Data.Kinds.Vector:
                var place = data.Place;
                var part = Add(12);
                BinaryPrimitives.WriteSingleLittleEndian(part, place.X);
                BinaryPrimitives.WriteSingleLittleEndian(part[4..], place.Y);
                BinaryPrimitives.WriteSingleLittleEndian(part[8..], place.Z);
                break;
            case Data.Kinds.Entity:
                BinaryPrimitives.WriteUInt64LittleEndian(Add(8), ((Entity)data.Inner).Id);
                break;
            case Data.Kinds.List:
                Write(data.List.Count);
                foreach (var item in data.List)
                    Write(item);
                break;
            case Data.Kinds.Map:
                Write(data.Map.Count);
                foreach (var (key, value) in data.Map)
                {
                    Write(key);
                    Write(value);
                }
                break;
        }
    }

    int Number() => BinaryPrimitives.ReadInt32LittleEndian(Take(4));

    string Text() => Encoding.UTF8.GetString(Take(Number()));

    public Data Read()
    {
        switch ((Data.Kinds)Take(1)[0])
        {
            case Data.Kinds.Bool: return Take(1)[0] != 0;
            case Data.Kinds.Number: return BinaryPrimitives.ReadDoubleLittleEndian(Take(8));
            case Data.Kinds.Text: return Text();
            case Data.Kinds.Vector:
                var three = Take(12);
                return new Vector(
                    BinaryPrimitives.ReadSingleLittleEndian(three),
                    BinaryPrimitives.ReadSingleLittleEndian(three[4..]),
                    BinaryPrimitives.ReadSingleLittleEndian(three[8..]));
            case Data.Kinds.Entity: return new Entity(BinaryPrimitives.ReadUInt64LittleEndian(Take(8)));
            case Data.Kinds.List:
                var count = Number();
                var list = new List<Data>(count);
                for (var i = 0; i < count; i++)
                    list.Add(Read());
                return list;
            case Data.Kinds.Map:
                var pairs = Number();
                var map = new Dictionary<string, Data>(pairs);
                for (var i = 0; i < pairs; i++)
                {
                    var key = Text();
                    map[key] = Read();
                }
                return map;
            default: return default;
        }
    }
}

public sealed partial class Host
{
    /// <summary>What the engine wrote, and what it can read.</summary>
    static readonly Bytes heard = new(), said = new();

    /// <summary>Room for bytes from the engine, and where it is.</summary>
    internal static unsafe int Room(int size)
    {
        heard.Clear(size);
        return (int)heard.Start;
    }

    internal static unsafe int Said() => (int)said.Start;

    /// <summary>Everything the engine asks for. Returns the length of the answer, below 0 for a problem.</summary>
    internal static int Enter(double id, int op, int count)
    {
        var before = current;
        try
        {
            var values = new Data[count];
            for (var i = 0; i < count; i++)
                values[i] = heard.Read();
            var result = Do((long)id, (Op)op, values);
            said.Clear();
            said.Write(result);
            return said.Length;
        }
        catch (Exception problem)
        {
            said.Clear();
            said.Write(Describe(problem));
            return -said.Length;
        }
        finally
        {
            current = before;
        }
    }

    bool Ask(int op, out Data answer, params ReadOnlySpan<Data> values)
    {
        said.Clear();
        foreach (var value in values)
            said.Write(value);
        var good = Bridge.Ask(op, values.Length, said.Length) != 0;
        answer = heard.Read();
        return good;
    }

    /// <summary>The scripts came with the page, and stay as they are.</summary>
    static (AssemblyLoadContext, Assembly) Open(string name) => (null, Assembly.Load(new AssemblyName(name)));
}

/// <summary>Only computers export games.</summary>
static class Libraries
{
    public static Data Needed(string folder, IEnumerable<string> files) => default;
}

/// <summary>
/// The functions that C# and JavaScript call in each other. .NET would write
/// this for [JSImport] and [JSExport], but only with a part of its SDK that
/// may be newer than the .NET of the game.
/// </summary>
static unsafe class Bridge
{
    static readonly JSFunctionBinding ask = JSFunctionBinding.BindJSFunction(
        "ask", "engine", [JSMarshalerType.Int32, JSMarshalerType.Int32, JSMarshalerType.Int32, JSMarshalerType.Int32]);

    public static int Ask(int op, int count, int length)
    {
        Span<JSMarshalerArgument> all = stackalloc JSMarshalerArgument[5];
        all[0].Initialize();
        all[1].Initialize();
        all[2].ToJS(op);
        all[3].ToJS(count);
        all[4].ToJS(length);
        JSFunctionBinding.InvokeJS(ask, all);
        all[1].ToManaged(out int good);
        return good;
    }

    // Arguments start at the third place, after a problem and the answer.

    internal static void __Wrapper_Enter_1(JSMarshalerArgument* all)
    {
        all[2].ToManaged(out double id);
        all[3].ToManaged(out int op);
        all[4].ToManaged(out int count);
        all[1].ToJS(Host.Enter(id, op, count));
    }

    internal static void __Wrapper_Room_1(JSMarshalerArgument* all)
    {
        all[2].ToManaged(out int size);
        all[1].ToJS(Host.Room(size));
    }

    internal static void __Wrapper_Said_1(JSMarshalerArgument* all) => all[1].ToJS(Host.Said());
}
