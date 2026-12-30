// Runs the scripts of a game, as `src/csharp.rs` asks for it. How the two reach
// each other is in `Native.cs` on computers and in `Browser.cs` in browsers.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.Loader;
using System.Text;

namespace RealEngine.Internal;

/// <summary>One object with one script.</summary>
sealed class State
{
    public string File;
    public Entity Entity;
    public Data Values;
    public Script Self;
    public bool Started, Failed;
}

/// <summary>All scripts of one world.</summary>
public sealed partial class Host
{
    internal enum Kinds { Function, Method, Get, Set }
    enum Op { New, Drop, Load, Create, Forget, Run, Deliver, Properties, Rest, Needs }

    // Calls to the engine that scripts do not see.
    const int ScriptsOf = -1, ReportOp = -2, LogOp = -3, SendOp = -4;

    static readonly Dictionary<long, Host> hosts = [];
    static long last;
    /// <summary>The world that lends itself to scripts at the moment, on this thread only.</summary>
    [ThreadStatic] static Host current;

    /// <summary>The script that runs at the moment. Its object is named with what it prints.</summary>
    State running;

    readonly Dictionary<string, int>[] items = [[], [], [], []];
    readonly Dictionary<ulong, List<State>> byObject = [];
    readonly Dictionary<string, Type> types = [];
    /// <summary>An untouched script of each type, to see which fields were changed.</summary>
    readonly Dictionary<Type, object> fresh = [];
    readonly Dictionary<(Type, string), MethodInfo[]> methods = [];
    List<State> order = [];
    /// <summary>The objects that are not active, whose scripts do nothing.</summary>
    HashSet<ulong> resting = [];
    /// <summary>Where the compiled scripts are, if they can be thrown away.</summary>
    AssemblyLoadContext scripts;
    Assembly assembly;

    Host(List<Data> list)
    {
        for (var i = 0; i < list.Count; i++)
            items[(int)list[i][1].Number][list[i][0].Text] = i;
    }

    // ---------------------------------------------------------- from the engine

    /// <summary>Tells how to reach the engine, if that is not known.</summary>
    partial void Connect(Data engine);

    static Data Do(long id, Op op, Data[] values)
    {
        if (op == Op.Needs)
            return Libraries.Needed(values[0].Text, values[1].List.Select(file => file.Text));
        if (op == Op.New)
        {
            var host = new Host(values[1].List);
            host.Connect(values[0]);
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
            case Op.Rest:
                resting = values[0].List.Select(one => one.Entity.Id).ToHashSet();
                break;
            case Op.Forget:
                var gone = values[0].List.Select(entity => entity.Entity.Id).ToHashSet();
                foreach (var entity in gone)
                    byObject.Remove(entity);
                order = order.Where(state => byObject.ContainsKey(state.Entity.Id)).ToList();
                break;
            case Op.Run:
                RunAll(values[0].Text, values[1].Number);
                break;
            case Op.Deliver:
                if (resting.Contains(values[0].Entity.Id))
                    break;
                var (target, name) = (values[0].Entity, values[1].Text);
                if (byObject.TryGetValue(target.Id, out var states))
                    foreach (var state in states.Where(state => state.Started && !state.Failed).ToArray())
                        Guard(state, () => CallNamed(state.Self, name, values[2].List.Cast<object>().ToArray()));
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
            if (state.Self == null || state.Failed || resting.Contains(state.Entity.Id))
                continue;
            var self = state.Self;
            running = state;
            try
            {
                switch (stage)
                {
                    case "start" when !state.Started:
                        state.Started = true;
                        self.Start();
                        break;
                    case "update" when state.Started:
                        self.RunTimers(delta);
                        self.Update(delta);
                        break;
                    case "fixed_update" when state.Started:
                        self.FixedUpdate(delta);
                        break;
                }
            }
            catch (Exception problem)
            {
                Fail(state, problem);
            }
        }
        running = null;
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

    internal static void Log(string text) => Current.Ask(LogOp, out _, text, Current.running?.Entity);

    // ----------------------------------------------------------------- problems

    static string Describe(Exception problem)
    {
        var text = problem is ScriptException ? problem.Message : $"{problem.Message} ({problem.GetType().Name})";
        var lines = new List<string>();
        var functions = new List<string>();
        foreach (var frame in new StackTrace(problem, true).GetFrames())
        {
            if (frame.GetMethod() is { DeclaringType: { } type } method && type.Assembly == current?.assembly)
                functions.Add($"`{type.Name}.{method.Name}`");
            var file = frame.GetFileName()?.Replace('\\', '/');
            const string start = "/project/";
            if (file == null || !file.StartsWith(start))
                continue;
            lines.Add($"{file[start.Length..]}:{frame.GetFileLineNumber()}");
        }
        // Browsers do not know the lines.
        if (lines.Count == 0 && functions.Count > 0)
            return $"{text}, in {string.Join(", called from ", functions)}";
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
        Ask(ReportOp, out _, state.File, Describe(problem), state.Entity);
    }

    void Guard(State state, Action run)
    {
        var before = running;
        running = state;
        try
        {
            run();
        }
        catch (Exception problem)
        {
            Fail(state, problem);
        }
        running = before;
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
        var self = (Script)New(TypeOf(state.File));
        self.Entity = state.Entity;
        var given = state.Values.Kind == Data.Kinds.Map ? state.Values.Map : [];
        foreach (var setting in Settings(self.GetType()))
        {
            // What the script does not offer any more is left out.
            if (given.TryGetValue(setting.Name, out var value) && IsFor(value, setting.FieldType))
                setting.SetValue(self, Given(value, setting.FieldType));
            else if (setting.FieldType == typeof(Event) && setting.GetValue(self) == null)
                setting.SetValue(self, new Event());
        }
        return self;
    }

    /// <summary>Whether the field still has the kind that the value was chosen for.</summary>
    static bool IsFor(Data value, Type type) => type == typeof(Event)
        ? value.Kind == Data.Kinds.List
        : value.Kind != Data.Kinds.List && (value.Kind != Data.Kinds.Entity || type == typeof(Entity));

    /// <summary>A value from the inspector as the script gets it.</summary>
    static object Given(Data value, Type type)
    {
        if (type == typeof(Event))
            return new Event(value);
        // No object is told as false.
        if (type == typeof(Entity))
            return value.Kind == Data.Kinds.Entity ? value.Entity : null;
        return value.To(type);
    }

    /// <summary>A new object of a type of the game. Its constructor may be private.</summary>
    static object New(Type type) =>
        Activator.CreateInstance(type, BindingFlags.DoNotWrapExceptions | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance, null, null, null);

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

    internal static IEnumerable<T> ScriptsOn<T>(Entity entity) where T : class =>
        Current.StatesOf(entity).Select(state => state.Self).OfType<T>();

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

    void CallNamed(object self, string name, object[] values)
    {
        var key = (self.GetType(), name);
        if (!methods.TryGetValue(key, out var found))
        {
            const BindingFlags all = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;
            found = methods[key] = self.GetType().GetMethods(all)
                .Where(method => Plain(method.Name) == Plain(name) && !method.IsGenericMethod && method.DeclaringType != typeof(object))
                .ToArray();
        }
        if (found.Length == 0)
            return;
        // As in Lua, values that the function does not want are left out.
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
                || field.FieldType == typeof(string) || field.FieldType == typeof(Vector)
                || field.FieldType == typeof(Entity) || field.FieldType == typeof(Event)));

    object FreshOf(Type type) => fresh.TryGetValue(type, out var script) ? script : fresh[type] = New(type);

    Data Properties(string file)
    {
        var type = TypeOf(file);
        var script = FreshOf(type);
        var list = Settings(type).Select(field =>
        {
            var item = new Dictionary<string, Data> { ["name"] = field.Name };
            if (field.FieldType == typeof(Entity))
                item["kind"] = "object";
            else if (field.FieldType == typeof(Event))
                item["kind"] = "event";
            else
                item["value"] = Data.Of(field.GetValue(script) ?? "");
            return (Data)item;
        }).ToList();
        for (var part = type; part != null && part != typeof(Script); part = part.BaseType)
            foreach (var method in part.GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly))
                if (!method.IsSpecialName && !method.IsGenericMethod && method.GetBaseDefinition().DeclaringType != typeof(object))
                    list.Add(new Dictionary<string, Data> { ["name"] = method.Name, ["kind"] = "function" });
        return list;
    }

    // ---------------------------------------------------------------- reloading

    void Load(string path, List<string> files)
    {
        var (next, loaded) = Open(path);
        var known = loaded.GetTypes().Where(type => !type.IsAbstract && !type.ContainsGenericParameters
            && type.IsSubclassOf(typeof(Script))).ToList();
        var (oldScripts, oldAssembly) = (scripts, assembly);
        var oldFresh = new Dictionary<Type, object>(fresh);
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
            if (state.Self == null || old == null)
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
                        return field.FieldType != typeof(Event) && !(IsFor(own, field.FieldType) && Equals(Given(own, field.FieldType), value));
                    return !Equals(field.GetValue(usual), value);
                });
                if (state.Started)
                    self.Reloaded();
            });
        }
        oldScripts?.Unload();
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
