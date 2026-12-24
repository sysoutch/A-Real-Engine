// The connection to the engine, whose other half is `src/csharp.rs`.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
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

/// <summary>One object with one script.</summary>
class State
{
    public string File;
    public Entity Entity;
    public Data Values;
    public Script Self;
    public bool Started, Failed;
}

/// <summary>All scripts of one world.</summary>
public sealed unsafe class Host
{
    internal enum Kinds { Function, Method, Get, Set }
    enum Op { New, Drop, Load, Create, Forget, Run, Deliver, Properties }

    // Calls to the engine that scripts do not see.
    const int ScriptsOf = -1, ReportOp = -2, LogOp = -3, SendOp = -4;

    static readonly Dictionary<long, Host> hosts = [];
    static long last;
    /// <summary>The world that lends itself to scripts at the moment, on this thread only.</summary>
    [ThreadStatic] static Host current;
    [ThreadStatic] static Arena arena;

    readonly delegate* unmanaged<int, Raw*, int, Raw*, int> engine;
    readonly Dictionary<string, int>[] items = [[], [], [], []];
    readonly Dictionary<ulong, List<State>> byObject = [];
    readonly Dictionary<string, Type> types = [];
    /// <summary>An untouched script of each type, to see which fields were changed.</summary>
    readonly Dictionary<Type, Script> fresh = [];
    readonly Dictionary<(Type, string), MethodInfo[]> methods = [];
    List<State> order = [];
    Scripts scripts;
    Assembly assembly;

    Host(IntPtr engine, List<Data> list)
    {
        this.engine = (delegate* unmanaged<int, Raw*, int, Raw*, int>)engine;
        for (var i = 0; i < list.Count; i++)
            items[(int)list[i][1].Number][list[i][0].Text] = i;
    }

    // ---------------------------------------------------------- from the engine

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

    static Data Do(long id, Op op, Data[] values)
    {
        if (op == Op.New)
        {
            var host = new Host((IntPtr)values[0].Entity.Id, values[1].List);
            lock (hosts)
            {
                if (last == 0)
                    Console.SetOut(new Output(Console.Out));
                hosts[++last] = host;
                return last;
            }
        }
        lock (hosts)
        {
            current = hosts[id];
            if (op == Op.Drop)
                hosts.Remove(id);
        }
        return current.Do(op, values);
    }

    Data Do(Op op, Data[] values)
    {
        switch (op)
        {
            case Op.Drop:
                scripts?.Unload();
                break;
            case Op.Load:
                Load(values[0].Text, values[1].List.Select(file => file.Text).ToList());
                break;
            case Op.Create:
                foreach (var entity in values[0].List)
                    StatesOf(entity.Entity);
                break;
            case Op.Forget:
                foreach (var entity in values[0].List)
                    byObject.Remove(entity.Entity.Id);
                order = order.Where(state => byObject.ContainsKey(state.Entity.Id)).ToList();
                break;
            case Op.Run:
                RunAll(values[0].Text, values[1].Number);
                break;
            case Op.Deliver:
                if (byObject.TryGetValue(values[0].Entity.Id, out var states))
                    foreach (var state in states.Where(state => state.Started && !state.Failed).ToArray())
                        Guard(state, () => CallNamed(state.Self, values[1].Text, values[2].List.Cast<object>().ToArray()));
                break;
            case Op.Properties:
                return Properties(values[0].Text);
        }
        return default;
    }

    void RunAll(string stage, float delta)
    {
        // Scripts can add others while they run.
        for (var i = 0; i < order.Count; i++)
        {
            var state = order[i];
            if (state.Self == null || state.Failed)
                continue;
            try
            {
                switch (stage)
                {
                    case "start" when !state.Started:
                        state.Started = true;
                        state.Self.Start();
                        break;
                    case "update" when state.Started:
                        state.Self.RunTimers(delta);
                        state.Self.Update(delta);
                        break;
                    case "fixed_update" when state.Started:
                        state.Self.FixedUpdate(delta);
                        break;
                }
            }
            catch (Exception problem)
            {
                Fail(state, problem);
            }
        }
    }

    // ------------------------------------------------------------ to the engine

    static Host Current => current
        ?? throw new ScriptException("the engine can only be used while it runs a script, not from other threads or tasks");

    internal static bool TryCall(Kinds kind, string name, out Data answer, params ReadOnlySpan<Data> values)
    {
        var host = Current;
        if (!host.items[(int)kind].TryGetValue(name, out var item))
        {
            answer = $"the engine has no `{name}`";
            return false;
        }
        return host.Ask(item, out answer, values);
    }

    internal static Data Call(Kinds kind, string name, params ReadOnlySpan<Data> values) =>
        TryCall(kind, name, out var answer, values) ? answer : throw new ScriptException(answer.ToString());

    internal static Data Function(string name, params ReadOnlySpan<Data> values) => Call(Kinds.Function, name, values);

    internal static void Log(string text) => Current.Ask(LogOp, out _, text);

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

    // ----------------------------------------------------------------- problems

    static string Describe(Exception problem)
    {
        var text = problem is ScriptException ? problem.Message : $"{problem.Message} ({problem.GetType().Name})";
        var lines = new List<string>();
        foreach (var frame in new StackTrace(problem, true).GetFrames())
        {
            var file = frame.GetFileName()?.Replace('\\', '/');
            const string start = "/project/";
            if (file == null || !file.StartsWith(start))
                continue;
            lines.Add($"{file[start.Length..]}:{frame.GetFileLineNumber()}");
        }
        if (lines.Count == 0)
            return text;
        var rest = lines.Skip(1).Select(line => $"\n    called from {line}");
        return $"{lines[0]}: {text}{string.Concat(rest)}";
    }

    void Fail(State state, Exception problem)
    {
        if (state.Failed)
            return;
        state.Failed = true;
        Ask(ReportOp, out _, state.File, Describe(problem));
    }

    void Guard(State state, Action run)
    {
        try
        {
            run();
        }
        catch (Exception problem)
        {
            Fail(state, problem);
        }
    }

    // ------------------------------------------------------- scripts of objects

    /// <summary>Created now if the object is new.</summary>
    List<State> StatesOf(Entity entity)
    {
        if (byObject.TryGetValue(entity.Id, out var states))
            return states;
        states = [];
        if (!Ask(ScriptsOf, out var wanted, entity) || wanted.IsNil)
            return states;
        byObject[entity.Id] = states;
        foreach (var item in wanted.List)
        {
            var state = new State { File = item["file"].Text, Entity = entity, Values = item["values"] };
            states.Add(state);
            order.Add(state);
            Guard(state, () => state.Self = Make(state));
        }
        return states;
    }

    Script Make(State state)
    {
        var self = New(TypeOf(state.File));
        self.Entity = state.Entity;
        if (state.Values.Kind == Data.Kinds.Map)
            foreach (var (name, value) in state.Values.Map)
                // Left out if the script does not offer it any more.
                if (Settings(self.GetType()).FirstOrDefault(field => field.Name == name) is { } setting)
                    setting.SetValue(self, value.To(setting.FieldType));
        return self;
    }

    static Script New(Type type) =>
        (Script)Activator.CreateInstance(type, BindingFlags.DoNotWrapExceptions | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance, null, null, null);

    Type TypeOf(string file) => types.TryGetValue(file, out var type) && type != null
        ? type
        : throw new ScriptException($"needs a class named `{ClassName(file)}` that is based on Script");

    /// <summary>"scripts/BigEnemy.cs" has "BigEnemy", and so does "scripts/big enemy.cs".</summary>
    static string ClassName(string file)
    {
        var name = new StringBuilder();
        var first = true;
        foreach (var letter in Path.GetFileNameWithoutExtension(file))
        {
            if (char.IsLetterOrDigit(letter))
                name.Append(first ? char.ToUpperInvariant(letter) : letter);
            first = !char.IsLetterOrDigit(letter);
        }
        if (name.Length == 0 || !char.IsLetter(name[0]))
            name.Insert(0, "Script");
        return name.ToString();
    }

    internal static T ScriptOf<T>(Entity entity) where T : class =>
        Current.StatesOf(entity).Select(state => state.Self).OfType<T>().FirstOrDefault();

    internal static void Send(Entity entity, string function, object[] values)
    {
        var host = Current;
        foreach (var state in host.StatesOf(entity).ToArray())
            if (state.Self != null && !state.Failed)
                host.Guard(state, () => host.CallNamed(state.Self, function, values));
        Data[] all;
        try
        {
            all = [entity, function, values.Select(Data.Of).ToList()];
        }
        catch (ScriptException)
        {
            return; // Nothing that another language would understand.
        }
        host.Ask(SendOp, out _, all);
    }

    /// <summary>"on_touch" and "OnTouch" are the same function.</summary>
    static string Plain(string name) => name.Replace("_", "").ToLowerInvariant();

    void CallNamed(Script self, string name, object[] values)
    {
        var key = (self.GetType(), name);
        if (!methods.TryGetValue(key, out var found))
        {
            const BindingFlags all = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;
            found = methods[key] = self.GetType().GetMethods(all)
                .Where(method => Plain(method.Name) == Plain(name) && !method.IsGenericMethod
                    && (method.DeclaringType != typeof(object)))
                .ToArray();
        }
        if (found.Length == 0)
            return;
        // Like in Lua, values that the function does not want are left out.
        var method = found.FirstOrDefault(method => method.GetParameters().Length == values.Length) ?? found[0];
        var parameters = method.GetParameters();
        var given = new object[parameters.Length];
        for (var i = 0; i < given.Length; i++)
        {
            var type = parameters[i].ParameterType;
            if (i >= values.Length)
                given[i] = parameters[i].HasDefaultValue ? parameters[i].DefaultValue : null;
            else if (values[i] == null || type.IsInstanceOfType(values[i]) && values[i] is not Data)
                given[i] = values[i];
            else
                given[i] = Data.Of(values[i]).To(type);
        }
        method.Invoke(self, BindingFlags.DoNotWrapExceptions, null, given, null);
    }

    // ----------------------------------------------------------------- settings

    static IEnumerable<FieldInfo> Settings(Type type) =>
        type.GetFields(BindingFlags.Public | BindingFlags.Instance).Where(field =>
            !field.IsInitOnly && (field.FieldType.IsPrimitive && field.FieldType != typeof(char)
                || field.FieldType == typeof(string) || field.FieldType == typeof(Vector)));

    Script FreshOf(Type type) => fresh.TryGetValue(type, out var script) ? script : fresh[type] = New(type);

    Data Properties(string file)
    {
        var type = TypeOf(file);
        var script = FreshOf(type);
        var list = Settings(type).Select(field => (Data)new Dictionary<string, Data>
        {
            ["name"] = field.Name,
            ["value"] = Data.Of(field.GetValue(script) ?? ""),
        });
        return list.ToList();
    }

    // ---------------------------------------------------------------- reloading

    void Load(string path, List<string> files)
    {
        var next = new Scripts();
        Assembly loaded;
        using (var stream = new MemoryStream(File.ReadAllBytes(path)))
            loaded = next.LoadFromStream(stream);
        var known = loaded.GetTypes().Where(type => type.IsSubclassOf(typeof(Script)) && !type.IsAbstract).ToList();
        var (oldScripts, oldAssembly) = (scripts, assembly);
        var oldFresh = new Dictionary<Type, Script>(fresh);
        (scripts, assembly) = (next, loaded);
        types.Clear();
        fresh.Clear();
        methods.Clear();
        foreach (var file in files)
            types[file] = known.FirstOrDefault(type => type.Name.Equals(ClassName(file), StringComparison.OrdinalIgnoreCase));
        if (oldAssembly == null)
        {
            // Objects may have been created before there was a version that works.
            foreach (var state in order)
                Guard(state, () => state.Self ??= Make(state));
            return;
        }

        var move = new Move(oldAssembly, loaded);
        var pairs = new List<(State State, Script Old, Script New)>();
        foreach (var state in order)
        {
            var old = state.Self;
            (state.Failed, state.Self) = (false, null);
            Guard(state, () => state.Self = Make(state));
            if (state.Self == null)
                continue;
            if (old == null)
                continue;
            move.Known[old] = state.Self;
            pairs.Add((state, old, state.Self));
        }
        move.Statics();
        foreach (var (state, old, self) in pairs)
        {
            oldFresh.TryGetValue(old.GetType(), out var usual);
            Guard(state, () =>
            {
                usual ??= oldFresh[old.GetType()] = New(old.GetType());
                var given = state.Values.Kind == Data.Kinds.Map ? state.Values.Map : [];
                move.Fields(old, self, typeof(Script), (field, value) =>
                {
                    // What nobody changed gets the new version's value.
                    if (given.TryGetValue(field.Name, out var own) && Settings(old.GetType()).Contains(field))
                        return !Equals(own.To(field.FieldType), value);
                    return !Equals(field.GetValue(usual), value);
                });
                if (state.Started)
                    self.Reloaded();
            });
        }
        oldScripts.Unload();
        Ask(LogOp, out _, "The C# scripts were loaded again");
    }
}

/// <summary>Brings values from the old version of the scripts into the new one.</summary>
class Move(Assembly old, Assembly next)
{
    const BindingFlags Own = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly;

    public readonly Dictionary<object, object> Known = new(ReferenceEqualityComparer.Instance);

    bool IsOld(Type type) => type.Assembly == old
        || type.HasElementType && IsOld(type.GetElementType())
        || type.IsGenericType && type.GetGenericArguments().Any(IsOld);

    /// <summary>What all scripts share, such as the coins that are left.</summary>
    public void Statics()
    {
        foreach (var type in old.GetTypes())
        {
            if (type.ContainsGenericParameters || type.Name.StartsWith('<') || next.GetType(type.FullName) is not { } target)
                continue;
            foreach (var field in type.GetFields(Own | BindingFlags.Static))
                if (!field.IsLiteral && !field.IsInitOnly)
                    Field(field, null, null, target);
        }
    }

    public void Fields(object from, object to, Type end, Func<FieldInfo, object, bool> wanted = null)
    {
        for (var type = from.GetType(); type != null && type != end && type != typeof(object); type = type.BaseType)
            foreach (var field in type.GetFields(Own | BindingFlags.Instance))
                if (wanted == null || wanted(field, field.GetValue(from)))
                    Field(field, from, to, to.GetType());
    }

    void Field(FieldInfo field, object from, object to, Type target)
    {
        FieldInfo place = null;
        for (var type = target; type != null && place == null; type = type.BaseType)
            place = type.GetField(field.Name, Own | (from == null ? BindingFlags.Static : BindingFlags.Instance));
        if (place != null && Value(field.GetValue(from), place.FieldType, out var value))
            place.SetValue(to, value);
    }

    /// <summary>Returns false if there is no such value in the new version.</summary>
    bool Value(object value, Type type, out object moved)
    {
        moved = value;
        if (value == null)
            return !type.IsValueType || Nullable.GetUnderlyingType(type) != null;
        if (Known.TryGetValue(value, out moved))
            return type.IsInstanceOfType(moved);
        moved = value;
        var from = value.GetType();
        if (value is Delegate || from.Name.StartsWith('<'))
            return false;
        if (!IsOld(from))
            return type.IsInstanceOfType(value);
        if (value is Script)
            return false; // It belongs to an object that is gone.
        if (New(from) is not { } into || !type.IsAssignableFrom(into))
            return false;
        if (into.IsEnum)
        {
            moved = Enum.ToObject(into, value);
            return true;
        }
        if (value is Array { Rank: 1 } array)
        {
            var copy = Array.CreateInstance(into.GetElementType(), array.Length);
            Known[value] = moved = copy;
            for (var i = 0; i < array.Length; i++)
                if (Value(array.GetValue(i), into.GetElementType(), out var item))
                    copy.SetValue(item, i);
            return true;
        }
        if (value is Array)
            return false;
        if (from.Assembly != old)
        {
            // Lists and dictionaries of the game's own types.
            moved = Activator.CreateInstance(into);
            Known[value] = moved;
            var types = into.GetGenericArguments();
            if (value is System.Collections.IDictionary pairs && moved is System.Collections.IDictionary map)
            {
                foreach (System.Collections.DictionaryEntry pair in pairs)
                    if (Value(pair.Key, types[0], out var key) && Value(pair.Value, types[1], out var item))
                        map[key] = item;
                return true;
            }
            if (value is System.Collections.IList items && moved is System.Collections.IList list)
            {
                foreach (var one in items)
                    if (Value(one, types[0], out var item))
                        list.Add(item);
                return true;
            }
            return false;
        }
        moved = RuntimeHelpers.GetUninitializedObject(into);
        if (!from.IsValueType)
            Known[value] = moved;
        Fields(value, moved, null);
        return true;
    }

    /// <summary>The same type in the new version.</summary>
    Type New(Type type)
    {
        if (type.Assembly == old && !type.IsGenericType)
            return next.GetType(type.FullName);
        if (type.IsArray)
            return New(type.GetElementType())?.MakeArrayType();
        if (!type.IsGenericType)
            return type;
        var definition = type.GetGenericTypeDefinition();
        if (definition.Assembly == old)
            definition = next.GetType(definition.FullName);
        var arguments = type.GetGenericArguments().Select(New).ToArray();
        return definition == null || arguments.Contains(null) ? null : definition.MakeGenericType(arguments);
    }
}

/// <summary>Shows what scripts write to <see cref="Console"/> with the other messages.</summary>
class Output(TextWriter other) : TextWriter
{
    [ThreadStatic] static StringBuilder line;

    public override Encoding Encoding => Encoding.UTF8;

    public override void Write(char letter)
    {
        line ??= new StringBuilder();
        if (letter == '\n')
        {
            var text = line.ToString();
            line.Clear();
            try
            {
                Host.Log(text);
            }
            catch (ScriptException)
            {
                other.WriteLine(text);
            }
        }
        else if (letter != '\r')
        {
            line.Append(letter);
        }
    }
}
