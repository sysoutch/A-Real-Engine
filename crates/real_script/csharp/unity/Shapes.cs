// Colors, curves and simple shapes.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using RealEngine;

namespace UnityEngine;

/// <summary>As on a screen: 0.5 is a middle gray. The engine counts light instead, so it is converted on the way.</summary>
[Serializable]
public struct Color(float r, float g, float b, float a = 1) : IEquatable<Color>
{
    public float r = r, g = g, b = b, a = a;

    public static Color red => new(1, 0, 0);
    public static Color green => new(0, 1, 0);
    public static Color blue => new(0, 0, 1);
    public static Color white => new(1, 1, 1);
    public static Color black => new(0, 0, 0);
    public static Color yellow => new(1, 0.92f, 0.016f);
    public static Color cyan => new(0, 1, 1);
    public static Color magenta => new(1, 0, 1);
    public static Color gray => new(0.5f, 0.5f, 0.5f);
    public static Color grey => gray;
    public static Color clear => new(0, 0, 0, 0);

    public readonly float grayscale => 0.299f * r + 0.587f * g + 0.114f * b;
    public readonly Color linear => new(Mathf.GammaToLinearSpace(r), Mathf.GammaToLinearSpace(g), Mathf.GammaToLinearSpace(b), a);
    public readonly Color gamma => new(Mathf.LinearToGammaSpace(r), Mathf.LinearToGammaSpace(g), Mathf.LinearToGammaSpace(b), a);

    public static Color Lerp(Color a, Color b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
    public static Color LerpUnclamped(Color a, Color b, float t) => a + (b - a) * t;

    public static Color HSVToRGB(float hue, float saturation, float value)
    {
        float Part(float shift)
        {
            var place = Mathf.Repeat(hue * 6 + shift, 6);
            return value * (1 - saturation * Mathf.Clamp01(MathF.Min(place, 4 - place)));
        }
        return new Color(Part(5), Part(3), Part(1));
    }

    public static void RGBToHSV(Color color, out float hue, out float saturation, out float value)
    {
        value = MathF.Max(color.r, MathF.Max(color.g, color.b));
        var range = value - MathF.Min(color.r, MathF.Min(color.g, color.b));
        saturation = value <= 0 ? 0 : range / value;
        hue = range <= 0 ? 0
            : value == color.r ? Mathf.Repeat((color.g - color.b) / range, 6) / 6
            : value == color.g ? ((color.b - color.r) / range + 2) / 6
            : ((color.r - color.g) / range + 4) / 6;
    }

    internal readonly Data ToEngine(bool withAlpha = true)
    {
        var light = linear;
        return withAlpha ? new List<Data> { light.r, light.g, light.b, light.a } : new Vector(light.r, light.g, light.b);
    }

    internal static Color FromEngine(Data data)
    {
        if (data.IsNil)
            return white;
        if (data.Kind == Data.Kinds.Vector)
            return new Color(data.Vector.X, data.Vector.Y, data.Vector.Z).gamma;
        return new Color(data[0].Number, data[1].Number, data[2].Number, data[3].Number).gamma;
    }

    public static Color operator +(Color a, Color b) => new(a.r + b.r, a.g + b.g, a.b + b.b, a.a + b.a);
    public static Color operator -(Color a, Color b) => new(a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a);
    public static Color operator *(Color a, Color b) => new(a.r * b.r, a.g * b.g, a.b * b.b, a.a * b.a);
    public static Color operator *(Color a, float b) => new(a.r * b, a.g * b, a.b * b, a.a * b);
    public static Color operator *(float a, Color b) => b * a;
    public static Color operator /(Color a, float b) => a * (1 / b);
    public static bool operator ==(Color a, Color b) => (Vector4)a == (Vector4)b;
    public static bool operator !=(Color a, Color b) => !(a == b);
    public static implicit operator Vector4(Color c) => new(c.r, c.g, c.b, c.a);
    public static implicit operator Color(Vector4 v) => new(v.x, v.y, v.z, v.w);

    public readonly bool Equals(Color other) => (r, g, b, a).Equals((other.r, other.g, other.b, other.a));
    public override readonly bool Equals(object other) => other is Color color && Equals(color);
    public override readonly int GetHashCode() => HashCode.Combine(r, g, b, a);
    public override readonly string ToString() => $"RGBA{Shown.Of("F3", r, g, b, a)}";
}

/// <summary>Each part from 0 to 255.</summary>
[Serializable]
public struct Color32(byte r, byte g, byte b, byte a)
{
    public byte r = r, g = g, b = b, a = a;

    static byte Part(float part) => (byte)MathF.Round(Mathf.Clamp01(part) * 255);

    public static implicit operator Color(Color32 c) => new(c.r / 255f, c.g / 255f, c.b / 255f, c.a / 255f);
    public static implicit operator Color32(Color c) => new(Part(c.r), Part(c.g), Part(c.b), Part(c.a));
    public override readonly string ToString() => $"RGBA({r}, {g}, {b}, {a})";
}

public static class ColorUtility
{
    public static string ToHtmlStringRGB(Color color) => ToHtmlStringRGBA(color)[..6];
    public static string ToHtmlStringRGBA(Color color)
    {
        Color32 c = color;
        return $"{c.r:X2}{c.g:X2}{c.b:X2}{c.a:X2}";
    }

    /// <summary>Knows "#ff8800", "#ff880080", "#f80" and names such as "red".</summary>
    public static bool TryParseHtmlString(string text, out Color color)
    {
        color = Color.white;
        text = text?.Trim() ?? "";
        if (!text.StartsWith('#'))
        {
            var named = typeof(Color).GetProperty(text.ToLowerInvariant(), typeof(Color));
            if (named?.GetMethod is not { IsStatic: true })
                return false;
            color = (Color)named.GetValue(null);
            return true;
        }
        var digits = text[1..];
        if (digits.Length is 3 or 4)
            digits = string.Concat(digits.Select(digit => $"{digit}{digit}"));
        if (digits.Length == 6)
            digits += "ff";
        if (digits.Length != 8 || !uint.TryParse(digits, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var all))
            return false;
        color = new Color32((byte)(all >> 24), (byte)(all >> 16), (byte)(all >> 8), (byte)all);
        return true;
    }
}

public struct Ray(Vector3 origin, Vector3 direction)
{
    public Vector3 origin = origin;
    Vector3 way = direction.normalized;

    public Vector3 direction { readonly get => way; set => way = value.normalized; }
    public readonly Vector3 GetPoint(float distance) => origin + way * distance;
    public override readonly string ToString() => $"Origin: {origin}, Dir: {way}";
}

public struct Ray2D(Vector2 origin, Vector2 direction)
{
    public Vector2 origin = origin;
    public Vector2 direction = direction.normalized;
    public readonly Vector2 GetPoint(float distance) => origin + direction * distance;
}

/// <summary>An endless flat surface, for example to find where the mouse points at the ground.</summary>
public struct Plane
{
    public Vector3 normal;
    public float distance;

    public Plane(Vector3 normal, Vector3 point)
    {
        this.normal = normal.normalized;
        distance = -Vector3.Dot(this.normal, point);
    }

    public Plane(Vector3 normal, float distance) => (this.normal, this.distance) = (normal.normalized, distance);

    public Plane(Vector3 a, Vector3 b, Vector3 c) : this(Vector3.Cross(b - a, c - a), a) { }

    public readonly bool Raycast(Ray ray, out float enter)
    {
        var towards = Vector3.Dot(ray.direction, normal);
        enter = MathF.Abs(towards) < 1e-6f ? 0 : -GetDistanceToPoint(ray.origin) / towards;
        return enter > 0;
    }

    public readonly float GetDistanceToPoint(Vector3 point) => Vector3.Dot(normal, point) + distance;
    public readonly bool GetSide(Vector3 point) => GetDistanceToPoint(point) > 0;
    public readonly Vector3 ClosestPointOnPlane(Vector3 point) => point - normal * GetDistanceToPoint(point);
}

[Serializable]
public struct Bounds(Vector3 center, Vector3 size)
{
    public Vector3 center = center;
    public Vector3 extents = size / 2;

    public Vector3 size { readonly get => extents * 2; set => extents = value / 2; }
    public Vector3 min { readonly get => center - extents; set => SetMinMax(value, max); }
    public Vector3 max { readonly get => center + extents; set => SetMinMax(min, value); }

    public void SetMinMax(Vector3 low, Vector3 high) => (center, extents) = ((low + high) / 2, (high - low) / 2);
    public void Encapsulate(Vector3 point) => SetMinMax(Vector3.Min(min, point), Vector3.Max(max, point));
    public void Encapsulate(Bounds other) => SetMinMax(Vector3.Min(min, other.min), Vector3.Max(max, other.max));
    public void Expand(float amount) => size += Vector3.one * amount;
    public readonly bool Contains(Vector3 point) => ClosestPoint(point).Equals(point);
    public readonly Vector3 ClosestPoint(Vector3 point) => Vector3.Max(min, Vector3.Min(max, point));
    public readonly float SqrDistance(Vector3 point) => (point - ClosestPoint(point)).sqrMagnitude;
    public readonly bool Intersects(Bounds other) =>
        min.x <= other.max.x && max.x >= other.min.x && min.y <= other.max.y && max.y >= other.min.y
        && min.z <= other.max.z && max.z >= other.min.z;
    public override readonly string ToString() => $"Center: {center}, Extents: {extents}";
}

[Serializable]
public struct Rect(float x, float y, float width, float height)
{
    public float x = x, y = y, width = width, height = height;

    public Rect(Vector2 position, Vector2 size) : this(position.x, position.y, size.x, size.y) { }

    public Vector2 position { readonly get => new(x, y); set => (x, y) = (value.x, value.y); }
    public Vector2 size { readonly get => new(width, height); set => (width, height) = (value.x, value.y); }
    public Vector2 center { readonly get => position + size / 2; set => position = value - size / 2; }
    public readonly float xMin => x;
    public readonly float yMin => y;
    public readonly float xMax => x + width;
    public readonly float yMax => y + height;
    public readonly Vector2 min => position;
    public readonly Vector2 max => position + size;

    public readonly bool Contains(Vector3 point) => point.x >= x && point.x < xMax && point.y >= y && point.y < yMax;
    public readonly bool Overlaps(Rect other) => other.xMax > x && other.x < xMax && other.yMax > y && other.y < yMax;
}

[Serializable]
public struct Keyframe(float time, float value, float inTangent = 0, float outTangent = 0)
{
    public float time = time, value = value, inTangent = inTangent, outTangent = outTangent;
}

/// <summary>A line through points. The inspector cannot draw one, so give it its points in the script.</summary>
[Serializable]
public class AnimationCurve(params Keyframe[] keys)
{
    List<Keyframe> all = [.. keys.OrderBy(key => key.time)];

    public Keyframe[] keys { get => [.. all]; set => all = [.. value.OrderBy(key => key.time)]; }
    public int length => all.Count;
    public Keyframe this[int index] => all[index];

    public static AnimationCurve Linear(float timeStart, float valueStart, float timeEnd, float valueEnd)
    {
        var slope = timeEnd == timeStart ? 0 : (valueEnd - valueStart) / (timeEnd - timeStart);
        return new(new Keyframe(timeStart, valueStart, slope, slope), new Keyframe(timeEnd, valueEnd, slope, slope));
    }
    public static AnimationCurve EaseInOut(float timeStart, float valueStart, float timeEnd, float valueEnd) =>
        new(new Keyframe(timeStart, valueStart), new Keyframe(timeEnd, valueEnd));
    public static AnimationCurve Constant(float timeStart, float timeEnd, float value) =>
        Linear(timeStart, value, timeEnd, value);

    public int AddKey(float time, float value) => AddKey(new Keyframe(time, value));
    public int AddKey(Keyframe key)
    {
        var place = all.FindIndex(other => other.time > key.time);
        place = place < 0 ? all.Count : place;
        all.Insert(place, key);
        return place;
    }

    public float Evaluate(float time)
    {
        if (all.Count == 0)
            return 0;
        var next = all.FindIndex(key => key.time > time);
        if (next < 0)
            return all[^1].value;
        if (next == 0)
            return all[0].value;
        var (a, b) = (all[next - 1], all[next]);
        var span = b.time - a.time;
        var t = (time - a.time) / span;
        var (t2, t3) = (t * t, t * t * t);
        return (2 * t3 - 3 * t2 + 1) * a.value + (t3 - 2 * t2 + t) * span * a.outTangent
            + (3 * t2 - 2 * t3) * b.value + (t3 - t2) * span * b.inTangent;
    }
}
