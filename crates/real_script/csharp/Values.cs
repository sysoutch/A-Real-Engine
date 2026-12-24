using System;
using System.Collections;
using System.Collections.Generic;
using System.Reflection;

namespace RealEngine;

/// <summary>A place, direction or speed. In 2D, Z decides what is drawn in front.</summary>
public struct Vector : IEquatable<Vector>
{
    public float X, Y, Z;

    public Vector(float x, float y, float z = 0)
    {
        X = x;
        Y = y;
        Z = z;
    }

    public static readonly Vector Zero = new(0, 0, 0);
    public static readonly Vector One = new(1, 1, 1);
    public static readonly Vector Up = new(0, 1, 0);
    public static readonly Vector Right = new(1, 0, 0);
    /// <summary>Where a camera without a rotation looks.</summary>
    public static readonly Vector Forward = new(0, 0, -1);

    public readonly float Length => MathF.Sqrt(X * X + Y * Y + Z * Z);

    /// <summary>The same direction with a length of 1, or zero.</summary>
    public readonly Vector Normalized
    {
        get
        {
            var length = Length;
            return length > 0 ? this / length : Zero;
        }
    }

    public readonly float Dot(Vector other) => X * other.X + Y * other.Y + Z * other.Z;

    public readonly Vector Cross(Vector other) => new(
        Y * other.Z - Z * other.Y,
        Z * other.X - X * other.Z,
        X * other.Y - Y * other.X);

    public readonly float Distance(Vector other) => (this - other).Length;

    /// <summary>The place that is <paramref name="part"/> (0 to 1) of the way to another.</summary>
    public readonly Vector Lerp(Vector other, float part) => this + (other - this) * part;

    /// <summary>The same direction, but not longer than this.</summary>
    public readonly Vector Limited(float longest)
    {
        var length = Length;
        return length > longest ? this * (longest / length) : this;
    }

    public static Vector operator +(Vector a, Vector b) => new(a.X + b.X, a.Y + b.Y, a.Z + b.Z);
    public static Vector operator -(Vector a, Vector b) => new(a.X - b.X, a.Y - b.Y, a.Z - b.Z);
    public static Vector operator -(Vector a) => new(-a.X, -a.Y, -a.Z);
    public static Vector operator *(Vector a, Vector b) => new(a.X * b.X, a.Y * b.Y, a.Z * b.Z);
    public static Vector operator *(Vector a, float b) => new(a.X * b, a.Y * b, a.Z * b);
    public static Vector operator *(float a, Vector b) => b * a;
    public static Vector operator /(Vector a, Vector b) => new(a.X / b.X, a.Y / b.Y, a.Z / b.Z);
    public static Vector operator /(Vector a, float b) => new(a.X / b, a.Y / b, a.Z / b);
    public static bool operator ==(Vector a, Vector b) => a.X == b.X && a.Y == b.Y && a.Z == b.Z;
    public static bool operator !=(Vector a, Vector b) => !(a == b);

    public readonly bool Equals(Vector other) => this == other;
    public override readonly bool Equals(object other) => other is Vector vector && this == vector;
    public override readonly int GetHashCode() => HashCode.Combine(X, Y, Z);
    public override readonly string ToString() => $"({X:g3}, {Y:g3}, {Z:g3})";
}

/// <summary>What the engine and scripts hand to each other, such as the settings of a component.</summary>
public readonly struct Data
{
    internal enum Kinds { Nil, Bool, Number, Text, Vector, Entity, List, Map }

    internal readonly Kinds Kind;
    internal readonly double Value;
    internal readonly Vector Place;
    internal readonly object Inner;

    Data(Kinds kind, double value = 0, Vector place = default, object inner = null)
    {
        Kind = kind;
        Value = value;
        Place = place;
        Inner = inner;
    }

    public static implicit operator Data(bool value) => new(Kinds.Bool, value ? 1 : 0);
    public static implicit operator Data(int value) => new(Kinds.Number, value);
    public static implicit operator Data(float value) => new(Kinds.Number, value);
    public static implicit operator Data(double value) => new(Kinds.Number, value);
    public static implicit operator Data(string value) => value == null ? default : new(Kinds.Text, inner: value);
    public static implicit operator Data(Vector value) => new(Kinds.Vector, place: value);
    public static implicit operator Data(Entity value) => value is null ? default : new(Kinds.Entity, inner: value);
    public static implicit operator Data(bool? value) => value is bool some ? some : default(Data);
    public static implicit operator Data(float? value) => value is float some ? some : default(Data);
    public static implicit operator Data(uint? value) => value is uint some ? (double)some : default(Data);
    public static implicit operator Data(Vector? value) => value is Vector some ? some : default(Data);
    public static implicit operator Data(List<Data> value) => new(Kinds.List, inner: value);
    public static implicit operator Data(Dictionary<string, Data> value) => new(Kinds.Map, inner: value);

    public bool IsNil => Kind == Kinds.Nil;
    public bool Bool => Kind == Kinds.Bool ? Value != 0 : throw Wrong("true or false");
    public float Number => (float)Double;
    public double Double => Kind == Kinds.Number ? Value : throw Wrong("a number");
    public string Text => Kind switch
    {
        Kinds.Text => (string)Inner,
        Kinds.Nil => null,
        _ => throw Wrong("text"),
    };
    public Vector Vector => Kind == Kinds.Vector ? Place : throw Wrong("a vector");
    public Entity Entity => Kind switch
    {
        Kinds.Entity => (Entity)Inner,
        Kinds.Nil => null,
        _ => throw Wrong("an object"),
    };

    internal List<Data> List => Kind switch
    {
        Kinds.List => (List<Data>)Inner,
        // An empty table could be either.
        Kinds.Nil => [],
        Kinds.Map when Map.Count == 0 => [],
        _ => throw Wrong("a list"),
    };
    internal Dictionary<string, Data> Map =>
        Kind == Kinds.Map ? (Dictionary<string, Data>)Inner : throw Wrong("a table");

    /// <summary>How many values a list or table has.</summary>
    public int Count => Kind switch
    {
        Kinds.List => List.Count,
        Kinds.Map => Map.Count,
        _ => 0,
    };
    public Data this[int index] => List[index];
    /// <summary>A named value of a table, or nil.</summary>
    public Data this[string name] => Map.TryGetValue(name, out var value) ? value : default;

    ScriptException Wrong(string wanted) => new($"this should be {wanted}, not {this}");

    /// <summary>Turns lists, dictionaries and <c>new { intensity = 5 }</c> into data.</summary>
    public static Data Of(object value) => Of(value, 16);

    static Data Of(object value, int depth)
    {
        if (depth == 0)
            throw new ScriptException("there are too many tables inside each other");
        switch (value)
        {
            case null: return default;
            case Data data: return data;
            case bool flag: return flag;
            case string text: return text;
            case Vector vector: return vector;
            case Entity entity: return entity;
            case UnityEngine.GameObject thing: return thing.Entity;
            case UnityEngine.Component part: return part.Entity;
            case UnityEngine.Vector3 vector: return UnityEngine.Mirror.ToEngine(vector);
            case UnityEngine.Vector2 vector: return new Vector(vector.x, vector.y);
            case UnityEngine.Quaternion turn: return UnityEngine.Mirror.AnglesToEngine(turn);
            case UnityEngine.Color color: return color.ToEngine();
            case Enum name: return name.ToString();
            case char letter: return letter.ToString();
            case byte or sbyte or short or ushort or int or uint or long or ulong or float or double or decimal:
                return Convert.ToDouble(value);
            case Delegate or Type or Script:
                throw new ScriptException($"the engine cannot use a {value.GetType().Name}");
            case IDictionary dictionary:
            {
                var map = new Dictionary<string, Data>();
                foreach (DictionaryEntry entry in dictionary)
                    map[entry.Key.ToString()] = Of(entry.Value, depth - 1);
                return map;
            }
            case IEnumerable items:
            {
                var list = new List<Data>();
                foreach (var item in items)
                    list.Add(Of(item, depth - 1));
                return list;
            }
        }
        var fields = new Dictionary<string, Data>();
        const BindingFlags all = BindingFlags.Public | BindingFlags.Instance;
        foreach (var property in value.GetType().GetProperties(all))
            if (property.GetIndexParameters().Length == 0)
                fields[property.Name] = Of(property.GetValue(value), depth - 1);
        foreach (var field in value.GetType().GetFields(all))
            fields[field.Name] = Of(field.GetValue(value), depth - 1);
        return fields;
    }

    /// <summary>The value as this type, for settings and the arguments of functions.</summary>
    internal object To(Type type)
    {
        if (type == typeof(Data)) return this;
        if (type == typeof(Vector)) return Vector;
        if (type == typeof(Entity)) return Entity;
        if (type == typeof(string)) return Kind == Kinds.Number ? Value.ToString() : Text;
        if (type == typeof(bool)) return Bool;
        if (type == typeof(UnityEngine.GameObject)) return Entity is { } thing ? new UnityEngine.GameObject(thing) : null;
        if (type == typeof(UnityEngine.Vector3)) return UnityEngine.Mirror.ToUnity(Vector);
        if (type == typeof(UnityEngine.Vector2)) return new UnityEngine.Vector2(Vector.X, Vector.Y);
        if (type.IsPrimitive) return Convert.ChangeType(Double, type);
        if (type == typeof(object))
            return Kind switch
            {
                Kinds.Nil => null,
                Kinds.Bool => Bool,
                Kinds.Number => Value,
                Kinds.Vector => Place,
                _ => Inner,
            };
        throw new ScriptException($"the engine has no {type.Name} to give");
    }

    public override string ToString() => Kind switch
    {
        Kinds.Nil => "nil",
        Kinds.Bool => Value != 0 ? "true" : "false",
        Kinds.Number => Value.ToString(),
        Kinds.Vector => Place.ToString(),
        Kinds.List => $"a list of {Count}",
        Kinds.Map => "a table",
        _ => Inner.ToString(),
    };
}

/// <summary>The engine could not do what a script asked for.</summary>
public class ScriptException(string message) : Exception(message);
