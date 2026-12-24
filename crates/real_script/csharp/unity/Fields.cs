// Fields of scripts from Unity in the inspector, and what is written there.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Reflection;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine;

/// <summary>Finds and calls functions by their names, also private ones and those of base classes.</summary>
static class Messages
{
    const BindingFlags Own = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly;

    internal static MethodInfo Find(Type type, string name)
    {
        var known = Host.Now.Found;
        if (known.TryGetValue((type, name), out var found))
            return found;
        for (var one = type; one != null && one.Assembly != typeof(Messages).Assembly && found == null; one = one.BaseType)
            found = one.GetMethods(Own).Where(method => method.Name == name && !method.IsGenericMethodDefinition && !method.IsAbstract)
                .OrderBy(method => method.GetParameters().Length).FirstOrDefault();
        return known[(type, name)] = found;
    }

    internal static bool Has(Type type, string name) => Find(type, name) != null;

    /// <summary>Values that the function does not want are left out.</summary>
    internal static object Call(object target, string name, params object[] values)
    {
        if (Find(target.GetType(), name) is not { } method)
            return null;
        var parameters = method.GetParameters();
        var given = new object[parameters.Length];
        for (var i = 0; i < given.Length; i++)
            given[i] = i < values.Length ? Fit(values[i], parameters[i].ParameterType) : parameters[i].HasDefaultValue ? parameters[i].DefaultValue : null;
        var answer = method.Invoke(target, BindingFlags.DoNotWrapExceptions, null, given, null);
        return answer;
    }

    static object Fit(object value, Type type) =>
        value is IConvertible && type.IsPrimitive && !type.IsInstanceOfType(value) ? Convert.ChangeType(value, type, CultureInfo.InvariantCulture) : value;

    /// <summary>A function such as Start or OnTriggerEnter, which may be a coroutine.</summary>
    internal static void Tell(MonoBehaviour body, string name, params object[] values)
    {
        if (Call(body, name, values) is IEnumerator routine && Find(body.GetType(), name).ReturnType == typeof(IEnumerator))
            body.StartCoroutine(routine);
    }
}

/// <summary>What the texts in the inspector mean.</summary>
static class References
{
    internal static bool Is(Type type) => typeof(Object).IsAssignableFrom(type) && !typeof(ScriptableObject).IsAssignableFrom(type);

    /// <summary>
    /// An object, a part of it or a file by its name: first inside of
    /// <paramref name="owner"/>, then in the scene, then among the prefabs.
    /// </summary>
    internal static Object Named(string name, Type type, Entity owner)
    {
        name = name?.Trim();
        if (string.IsNullOrEmpty(name))
            return null;
        if (type.IsSubclassOf(typeof(Asset)))
        {
            var file = (Asset)Activator.CreateInstance(type);
            file.File = name;
            return file;
        }
        foreach (var thing in Things(name, owner))
            if (type.IsAssignableFrom(typeof(GameObject)) || type == typeof(GameObject))
                return thing;
            else if (thing.Part(type) is Object part)
                return part;
        return null;
    }

    static IEnumerable<GameObject> Things(string name, Entity owner)
    {
        if (owner is not null)
        {
            foreach (var one in GameObject.Below(owner, true).Where(one => one.Name == name))
                yield return new GameObject(one);
            if (name.Contains('/') && new GameObject(owner).transform.Find(name) is { } inside)
                yield return inside.gameObject;
        }
        foreach (var one in Engine.FindAll(name))
            yield return new GameObject(one);
        if (name.Contains('/') && GameObject.Find(name) is { } deep)
            yield return deep;
        if (GameObject.IsPrefab(name))
            yield return new GameObject(name, true);
    }
}

/// <summary>One line of the inspector.</summary>
sealed class Setting(string name, FieldInfo[] path)
{
    public readonly string Name = name;
    public readonly FieldInfo Field = path[^1];
    public Type Type => Field.FieldType;
    /// <summary>It names an object, which can only be found when all are there.</summary>
    public bool IsReference => References.Is(Item(Type) ?? Type);

    /// <summary>What a list or an array is made of.</summary>
    static Type Item(Type type) => type.IsArray ? type.GetElementType()
        : type.IsGenericType && type.GetGenericTypeDefinition() == typeof(List<>) ? type.GetGenericArguments()[0] : null;

    public object Get(object script) => path.Aggregate(script, (owner, field) => owner == null ? null : field.GetValue(owner));

    void Put(object script, object value)
    {
        // Structs are copies, so each one is written back into its owner.
        var owners = new List<object> { script };
        foreach (var field in path[..^1])
            owners.Add(field.GetValue(owners[^1]) ?? Host.Make(field.FieldType));
        for (var i = path.Length - 1; i >= 0; i--)
        {
            path[i].SetValue(owners[i], value);
            value = owners[i];
        }
    }

    // ------------------------------------------------------------- finding them

    const BindingFlags Own = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly;

    /// <summary>Public fields, and private ones with [SerializeField].</summary>
    static IEnumerable<FieldInfo> Fields(Type type, bool hidden)
    {
        if (type == null || type.Assembly == typeof(Setting).Assembly || type == typeof(object) || type == typeof(ValueType))
            return [];
        var own = type.GetFields(Own).Where(field => !field.IsInitOnly && !field.IsNotSerialized
            && (field.IsPublic || field.IsDefined(typeof(SerializeField), false))
            && (hidden || !field.IsDefined(typeof(HideInInspector), false)));
        return Fields(type.BaseType, hidden).Concat(own);
    }

    internal static List<Setting> Of(Type type) => Of(type, "", [], 0).ToList();

    static IEnumerable<Setting> Of(Type type, string start, FieldInfo[] path, int depth)
    {
        foreach (var field in Fields(type, false))
        {
            FieldInfo[] all = [.. path, field];
            if (Known(field.FieldType))
                yield return new Setting(start + field.Name, all);
            else if (depth < 3 && IsGroup(field.FieldType))
                foreach (var inner in Of(field.FieldType, $"{start}{field.Name}.", all, depth + 1))
                    yield return inner;
        }
    }

    /// <summary>A [Serializable] type of the game, whose fields are shown one by one.</summary>
    static bool IsGroup(Type type) => type.IsSerializable && !type.IsPrimitive && !type.IsEnum && !type.IsArray && !type.IsAbstract && !type.IsGenericType
        && type != typeof(string) && type.Assembly != typeof(Setting).Assembly && type.Assembly != typeof(object).Assembly && !typeof(Object).IsAssignableFrom(type);

    static bool Known(Type type) => IsSingle(type) || Item(type) is { } item && (References.Is(item) || item == typeof(string) || IsNumber(item) || item.IsEnum);
    static bool IsNumber(Type type) => type.IsPrimitive && type != typeof(char) && type != typeof(bool);
    static readonly HashSet<Type> values =
    [
        typeof(bool), typeof(string), typeof(Vector2), typeof(Vector3), typeof(Vector2Int), typeof(Vector3Int), typeof(Quaternion),
        typeof(Color), typeof(Color32), typeof(LayerMask), typeof(Vector),
    ];
    static bool IsSingle(Type type) => IsNumber(type) || type.IsEnum || values.Contains(type) || References.Is(type);

    // ------------------------------------------------------------ to and from

    /// <summary>The value of a script as the inspector shows it.</summary>
    public Data Show(object script) => Show(Get(script), Type);

    static Data Show(object value, Type type)
    {
        if (Item(type) is { } item)
            return value is not IEnumerable all || References.Is(item) ? ""
                : string.Join(item == typeof(string) ? " | " : ", ", all.Cast<object>().Select(one => Convert.ToString(one, CultureInfo.InvariantCulture)));
        return value switch
        {
            null or Object => "",
            Enum name => name.ToString(),
            Vector3 v => new Vector(v.x, v.y, v.z),
            Vector2 v => new Vector(v.x, v.y),
            Vector3Int v => new Vector(v.x, v.y, v.z),
            Vector2Int v => new Vector(v.x, v.y),
            Quaternion turn => turn.eulerAngles is var angles ? new Vector(angles.x, angles.y, angles.z) : default,
            Color color => Text(color),
            Color32 color => Text(color),
            LayerMask mask => mask.value,
            _ => Data.Of(value),
        };
    }
    static string Text(Color color) => "#" + (color.a >= 1 ? ColorUtility.ToHtmlStringRGB(color) : ColorUtility.ToHtmlStringRGBA(color)).ToLowerInvariant();

    /// <summary>Brings what is written in the inspector into the script.</summary>
    public void Write(object script, Data value, Entity owner)
    {
        object read;
        try
        {
            read = Read(value, Type, owner);
        }
        catch (Exception problem) when (problem is FormatException or ArgumentException or OverflowException or InvalidCastException)
        {
            throw new ScriptException($"the field `{Name}` cannot be `{value}`{(Type.IsEnum ? $", only one of {string.Join(", ", Enum.GetNames(Type))}" : "")}");
        }
        if (IsReference && Item(Type) == null && read == null && !string.IsNullOrWhiteSpace(value.Text))
            Host.Now.LogError(Lost(value.Text, Type));
        if (Field.GetCustomAttribute<RangeAttribute>() is { } range)
            read = Limit(read, range.min, range.max);
        if (Field.GetCustomAttribute<MinAttribute>() is { } least)
            read = Limit(read, least.min, double.MaxValue);
        Put(script, read);
    }

    string Lost(string name, Type type) => $"the field `{Name}` names `{name}`, but there is no object or prefab with this name"
        + (type == typeof(GameObject) || type == typeof(Transform) ? "" : $" that has a {type.Name}");

    static object Limit(object value, double low, double high) => value switch
    {
        IConvertible number when IsNumber(value.GetType()) => Convert.ChangeType(Math.Clamp(number.ToDouble(null), low, high), value.GetType()),
        _ => value,
    };

    object Read(Data value, Type type, Entity owner)
    {
        if (Item(type) is { } item)
        {
            var parts = (value.Kind == Data.Kinds.Number ? value.ToString() : value.Text ?? "").Split(item == typeof(string) ? '|' : ',',
                StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries);
            var list = (IList)Activator.CreateInstance(typeof(List<>).MakeGenericType(item));
            foreach (var part in parts)
            {
                var one = References.Is(item) ? References.Named(part, item, owner)
                    : item == typeof(string) ? part : item.IsEnum ? Enum.Parse(item, part, true) : Convert.ChangeType(part, item, CultureInfo.InvariantCulture);
                if (one == null)
                    Host.Now.LogError(Lost(part, item));
                list.Add(one);
            }
            if (!type.IsArray)
                return list;
            var array = Array.CreateInstance(item, list.Count);
            list.CopyTo(array, 0);
            return array;
        }
        if (References.Is(type))
            return References.Named(value.Text, type, owner);
        if (type.IsEnum)
            return value.Kind == Data.Kinds.Number ? Enum.ToObject(type, (long)value.Double) : Enum.Parse(type, value.Text, true);
        if (type == typeof(LayerMask))
            return (LayerMask)(int)(long)value.Double;
        if (type == typeof(Color) || type == typeof(Color32))
        {
            if (!ColorUtility.TryParseHtmlString(value.Text, out var color))
                throw new ScriptException($"the field `{Name}` needs a color such as #ff8800, not `{value}`");
            return type == typeof(Color) ? color : (object)(Color32)color;
        }
        if (type == typeof(Vector) || value.Kind != Data.Kinds.Vector)
            return value.To(type);
        var v = value.Vector;
        return type == typeof(Vector3) ? new Vector3(v.X, v.Y, v.Z)
            : type == typeof(Vector2) ? new Vector2(v.X, v.Y)
            : type == typeof(Vector3Int) ? new Vector3Int((int)v.X, (int)v.Y, (int)v.Z)
            : type == typeof(Vector2Int) ? new Vector2Int((int)v.X, (int)v.Y)
            : type == typeof(Quaternion) ? Quaternion.Euler(v.X, v.Y, v.Z)
            : value.To(type);
    }

    /// <summary>
    /// Copies the values that Unity saves, also hidden ones. <paramref name="same"/>
    /// gives what stands for an object in the copy.
    /// </summary>
    internal static void Copy(object from, object to, Func<object, object> same)
    {
        foreach (var field in Fields(from.GetType(), true))
        {
            var value = field.GetValue(from);
            if (value is not Events.UnityEventBase)
                field.SetValue(to, CopyOf(value, same));
        }
    }

    static object CopyOf(object value, Func<object, object> same)
    {
        switch (value)
        {
            case Object:
                return same(value);
            case Array { Rank: 1 } array:
                var copy = Array.CreateInstance(array.GetType().GetElementType(), array.Length);
                for (var i = 0; i < copy.Length; i++)
                    copy.SetValue(CopyOf(array.GetValue(i), same), i);
                return copy;
            case IList list when Item(value.GetType()) != null:
                var all = (IList)Host.Make(value.GetType());
                foreach (var one in list)
                    all.Add(CopyOf(one, same));
                return all;
            case { } group when IsGroup(group.GetType()):
                var made = Host.Make(group.GetType());
                Copy(group, made, same);
                return made;
            default:
                return value;
        }
    }

    /// <summary>In Unity, texts, lists, events and groups of fields are never null after a scene was loaded.</summary>
    internal static void Fill(object script, int depth = 0)
    {
        foreach (var field in Fields(script.GetType(), true))
        {
            var type = field.FieldType;
            if (field.GetValue(script) is { } there)
            {
                if (IsGroup(type) && depth < 3)
                {
                    Fill(there, depth + 1);
                    field.SetValue(script, there);
                }
            }
            else if (type == typeof(string))
                field.SetValue(script, "");
            else if (type.IsArray && type.GetArrayRank() == 1)
                field.SetValue(script, Array.CreateInstance(type.GetElementType(), 0));
            else if (type == typeof(AnimationCurve) || typeof(Events.UnityEventBase).IsAssignableFrom(type) && !type.IsAbstract || Item(type) != null || IsGroup(type) && depth < 3)
            {
                var made = type == typeof(AnimationCurve) ? new AnimationCurve() : Host.Make(type);
                if (IsGroup(type))
                    Fill(made, depth + 1);
                field.SetValue(script, made);
            }
        }
    }
}
