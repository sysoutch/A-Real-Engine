// Vectors with the names that scripts from Unity use. Written for this engine
// from the public documentation of those names.
using System;
using System.Globalization;

namespace UnityEngine;

static class Shown
{
    /// <summary>"(1.00, 2.50)", the same on every computer.</summary>
    public static string Of(string format, params ReadOnlySpan<float> parts)
    {
        var texts = new string[parts.Length];
        for (var i = 0; i < parts.Length; i++)
            texts[i] = parts[i].ToString(format ?? "F2", CultureInfo.InvariantCulture);
        return $"({string.Join(", ", texts)})";
    }
}

[Serializable]
public struct Vector2 : IEquatable<Vector2>
{
    public const float kEpsilon = 1e-5f;

    public float x, y;

    public Vector2(float x, float y) => (this.x, this.y) = (x, y);

    public static Vector2 zero => new(0, 0);
    public static Vector2 one => new(1, 1);
    public static Vector2 up => new(0, 1);
    public static Vector2 down => new(0, -1);
    public static Vector2 left => new(-1, 0);
    public static Vector2 right => new(1, 0);
    public static Vector2 positiveInfinity => new(float.PositiveInfinity, float.PositiveInfinity);
    public static Vector2 negativeInfinity => new(float.NegativeInfinity, float.NegativeInfinity);

    public float this[int index]
    {
        readonly get => index switch { 0 => x, 1 => y, _ => throw new IndexOutOfRangeException() };
        set
        {
            if (index == 0) x = value;
            else if (index == 1) y = value;
            else throw new IndexOutOfRangeException();
        }
    }

    public readonly float sqrMagnitude => x * x + y * y;
    public readonly float magnitude => MathF.Sqrt(sqrMagnitude);
    public readonly Vector2 normalized => magnitude is > kEpsilon and var length ? this / length : zero;

    public void Normalize() => this = normalized;
    public void Set(float newX, float newY) => (x, y) = (newX, newY);
    public void Scale(Vector2 by) => this *= by;

    public static float Dot(Vector2 a, Vector2 b) => a.x * b.x + a.y * b.y;
    public static float Distance(Vector2 a, Vector2 b) => (a - b).magnitude;
    public static float SqrMagnitude(Vector2 a) => a.sqrMagnitude;
    public static Vector2 Scale(Vector2 a, Vector2 b) => a * b;
    public static Vector2 Min(Vector2 a, Vector2 b) => new(MathF.Min(a.x, b.x), MathF.Min(a.y, b.y));
    public static Vector2 Max(Vector2 a, Vector2 b) => new(MathF.Max(a.x, b.x), MathF.Max(a.y, b.y));
    public static Vector2 Lerp(Vector2 a, Vector2 b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
    public static Vector2 LerpUnclamped(Vector2 a, Vector2 b, float t) => a + (b - a) * t;
    public static Vector2 MoveTowards(Vector2 from, Vector2 to, float step) => Vector3.MoveTowards(from, to, step);
    public static Vector2 ClampMagnitude(Vector2 a, float longest) => Vector3.ClampMagnitude(a, longest);
    public static Vector2 Perpendicular(Vector2 a) => new(-a.y, a.x);
    public static Vector2 Reflect(Vector2 way, Vector2 normal) => way - normal * (2 * Dot(way, normal));
    public static float Angle(Vector2 a, Vector2 b) => Vector3.Angle(a, b);
    public static float SignedAngle(Vector2 a, Vector2 b) => Angle(a, b) * Mathf.Sign(a.x * b.y - a.y * b.x);

    public static Vector2 SmoothDamp(Vector2 from, Vector2 to, ref Vector2 velocity, float time,
        float maxSpeed = float.PositiveInfinity, float? deltaTime = null)
    {
        Vector3 speed = velocity;
        var next = Vector3.SmoothDamp(from, to, ref speed, time, maxSpeed, deltaTime);
        velocity = speed;
        return next;
    }

    public static Vector2 operator +(Vector2 a, Vector2 b) => new(a.x + b.x, a.y + b.y);
    public static Vector2 operator -(Vector2 a, Vector2 b) => new(a.x - b.x, a.y - b.y);
    public static Vector2 operator -(Vector2 a) => new(-a.x, -a.y);
    public static Vector2 operator *(Vector2 a, Vector2 b) => new(a.x * b.x, a.y * b.y);
    public static Vector2 operator *(Vector2 a, float b) => new(a.x * b, a.y * b);
    public static Vector2 operator *(float a, Vector2 b) => b * a;
    public static Vector2 operator /(Vector2 a, Vector2 b) => new(a.x / b.x, a.y / b.y);
    public static Vector2 operator /(Vector2 a, float b) => new(a.x / b, a.y / b);
    /// <summary>Nearly the same, as in Unity.</summary>
    public static bool operator ==(Vector2 a, Vector2 b) => (a - b).sqrMagnitude < 1e-10f;
    public static bool operator !=(Vector2 a, Vector2 b) => !(a == b);

    public static implicit operator Vector2(Vector3 v) => new(v.x, v.y);
    public static implicit operator Vector3(Vector2 v) => new(v.x, v.y, 0);

    public readonly bool Equals(Vector2 other) => x.Equals(other.x) && y.Equals(other.y);
    public override readonly bool Equals(object other) => other is Vector2 vector && Equals(vector);
    public override readonly int GetHashCode() => HashCode.Combine(x, y);
    public override readonly string ToString() => ToString(null);
    public readonly string ToString(string format) => Shown.Of(format, x, y);
}

/// <summary>
/// X is right, Y is up and Z is forward, as Unity scripts expect. Everything
/// that the engine gets or gives is mirrored on the way: see <see cref="Mirror"/>.
/// </summary>
[Serializable]
public struct Vector3 : IEquatable<Vector3>
{
    public const float kEpsilon = 1e-5f;

    public float x, y, z;

    public Vector3(float x, float y, float z = 0) => (this.x, this.y, this.z) = (x, y, z);

    public static Vector3 zero => new(0, 0, 0);
    public static Vector3 one => new(1, 1, 1);
    public static Vector3 up => new(0, 1, 0);
    public static Vector3 down => new(0, -1, 0);
    public static Vector3 left => new(-1, 0, 0);
    public static Vector3 right => new(1, 0, 0);
    public static Vector3 forward => new(0, 0, 1);
    public static Vector3 back => new(0, 0, -1);
    public static Vector3 positiveInfinity => one * float.PositiveInfinity;
    public static Vector3 negativeInfinity => one * float.NegativeInfinity;

    public float this[int index]
    {
        readonly get => index switch { 0 => x, 1 => y, 2 => z, _ => throw new IndexOutOfRangeException() };
        set
        {
            if (index == 0) x = value;
            else if (index == 1) y = value;
            else if (index == 2) z = value;
            else throw new IndexOutOfRangeException();
        }
    }

    public readonly float sqrMagnitude => x * x + y * y + z * z;
    public readonly float magnitude => MathF.Sqrt(sqrMagnitude);
    public readonly Vector3 normalized => magnitude is > kEpsilon and var length ? this / length : zero;

    public void Normalize() => this = normalized;
    public void Set(float newX, float newY, float newZ) => (x, y, z) = (newX, newY, newZ);
    public void Scale(Vector3 by) => this = Scale(this, by);

    public static Vector3 Normalize(Vector3 a) => a.normalized;
    public static float Magnitude(Vector3 a) => a.magnitude;
    public static float SqrMagnitude(Vector3 a) => a.sqrMagnitude;
    public static float Dot(Vector3 a, Vector3 b) => a.x * b.x + a.y * b.y + a.z * b.z;
    public static Vector3 Cross(Vector3 a, Vector3 b) =>
        new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    public static float Distance(Vector3 a, Vector3 b) => (a - b).magnitude;
    public static Vector3 Scale(Vector3 a, Vector3 b) => new(a.x * b.x, a.y * b.y, a.z * b.z);
    public static Vector3 Min(Vector3 a, Vector3 b) => new(MathF.Min(a.x, b.x), MathF.Min(a.y, b.y), MathF.Min(a.z, b.z));
    public static Vector3 Max(Vector3 a, Vector3 b) => new(MathF.Max(a.x, b.x), MathF.Max(a.y, b.y), MathF.Max(a.z, b.z));
    public static Vector3 Lerp(Vector3 a, Vector3 b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
    public static Vector3 LerpUnclamped(Vector3 a, Vector3 b, float t) => a + (b - a) * t;

    /// <summary>Turns from one direction to the other.</summary>
    public static Vector3 Slerp(Vector3 a, Vector3 b, float t)
    {
        t = Mathf.Clamp01(t);
        var angle = Angle(a, b);
        if (angle < 0.01f || a.sqrMagnitude == 0 || b.sqrMagnitude == 0)
            return LerpUnclamped(a, b, t);
        var axis = Cross(a, b);
        if (axis.sqrMagnitude < 1e-12f * a.sqrMagnitude * b.sqrMagnitude)
            axis = Cross(a, MathF.Abs(a.normalized.y) < 0.9f ? up : right);
        return Quaternion.AngleAxis(angle * t, axis) * a.normalized * Mathf.Lerp(a.magnitude, b.magnitude, t);
    }

    public static Vector3 MoveTowards(Vector3 from, Vector3 to, float step)
    {
        var way = to - from;
        var length = way.magnitude;
        return length <= step || length == 0 ? to : from + way / length * step;
    }

    public static Vector3 RotateTowards(Vector3 from, Vector3 to, float maxRadians, float maxLength)
    {
        var angle = Angle(from, to) * Mathf.Deg2Rad;
        var way = angle < 1e-5f ? to : Slerp(from.normalized, to.normalized, maxRadians / angle);
        return way.normalized * Mathf.MoveTowards(from.magnitude, to.magnitude, maxLength);
    }

    public static Vector3 ClampMagnitude(Vector3 a, float longest) =>
        a.sqrMagnitude > longest * longest ? a.normalized * longest : a;

    public static Vector3 Project(Vector3 a, Vector3 on) =>
        on.sqrMagnitude < 1e-12f ? zero : on * (Dot(a, on) / on.sqrMagnitude);
    public static Vector3 ProjectOnPlane(Vector3 a, Vector3 normal) => a - Project(a, normal);
    public static Vector3 Reflect(Vector3 way, Vector3 normal) => way - normal * (2 * Dot(way, normal));

    public static float Angle(Vector3 a, Vector3 b)
    {
        var lengths = MathF.Sqrt(a.sqrMagnitude * b.sqrMagnitude);
        return lengths < 1e-15f ? 0 : MathF.Acos(Math.Clamp(Dot(a, b) / lengths, -1, 1)) * Mathf.Rad2Deg;
    }

    public static float SignedAngle(Vector3 a, Vector3 b, Vector3 axis) =>
        Angle(a, b) * Mathf.Sign(Dot(axis, Cross(a, b)));

    public static Vector3 SmoothDamp(Vector3 from, Vector3 to, ref Vector3 velocity, float time,
        float maxSpeed = float.PositiveInfinity, float? deltaTime = null)
    {
        var way = ClampMagnitude(from - to, maxSpeed * MathF.Max(time, 1e-4f));
        // Three numbers that each come to rest at zero.
        var rest = from - way;
        var next = new Vector3(
            Mathf.SmoothDamp(from.x, rest.x, ref velocity.x, time, float.PositiveInfinity, deltaTime),
            Mathf.SmoothDamp(from.y, rest.y, ref velocity.y, time, float.PositiveInfinity, deltaTime),
            Mathf.SmoothDamp(from.z, rest.z, ref velocity.z, time, float.PositiveInfinity, deltaTime));
        return next;
    }

    public static Vector3 operator +(Vector3 a, Vector3 b) => new(a.x + b.x, a.y + b.y, a.z + b.z);
    public static Vector3 operator -(Vector3 a, Vector3 b) => new(a.x - b.x, a.y - b.y, a.z - b.z);
    public static Vector3 operator -(Vector3 a) => new(-a.x, -a.y, -a.z);
    public static Vector3 operator *(Vector3 a, float b) => new(a.x * b, a.y * b, a.z * b);
    public static Vector3 operator *(float a, Vector3 b) => b * a;
    public static Vector3 operator /(Vector3 a, float b) => new(a.x / b, a.y / b, a.z / b);
    /// <summary>Nearly the same, as in Unity.</summary>
    public static bool operator ==(Vector3 a, Vector3 b) => (a - b).sqrMagnitude < 1e-10f;
    public static bool operator !=(Vector3 a, Vector3 b) => !(a == b);

    public readonly bool Equals(Vector3 other) => x.Equals(other.x) && y.Equals(other.y) && z.Equals(other.z);
    public override readonly bool Equals(object other) => other is Vector3 vector && Equals(vector);
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z);
    public override readonly string ToString() => ToString(null);
    public readonly string ToString(string format) => Shown.Of(format, x, y, z);
}

[Serializable]
public struct Vector4(float x, float y, float z = 0, float w = 0) : IEquatable<Vector4>
{
    public float x = x, y = y, z = z, w = w;

    public readonly float sqrMagnitude => x * x + y * y + z * z + w * w;
    public readonly float magnitude => MathF.Sqrt(sqrMagnitude);

    public static Vector4 zero => new(0, 0);
    public static Vector4 one => new(1, 1, 1, 1);

    public static Vector4 operator +(Vector4 a, Vector4 b) => new(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w);
    public static Vector4 operator -(Vector4 a, Vector4 b) => new(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w);
    public static Vector4 operator *(Vector4 a, float b) => new(a.x * b, a.y * b, a.z * b, a.w * b);
    public static bool operator ==(Vector4 a, Vector4 b) => (a - b).sqrMagnitude < 1e-10f;
    public static bool operator !=(Vector4 a, Vector4 b) => !(a == b);
    public static implicit operator Vector4(Vector3 v) => new(v.x, v.y, v.z);
    public static implicit operator Vector3(Vector4 v) => new(v.x, v.y, v.z);

    public readonly bool Equals(Vector4 other) => (x, y, z, w).Equals((other.x, other.y, other.z, other.w));
    public override readonly bool Equals(object other) => other is Vector4 vector && Equals(vector);
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z, w);
    public override readonly string ToString() => Shown.Of(null, x, y, z, w);
}

[Serializable]
public struct Vector2Int(int x, int y) : IEquatable<Vector2Int>
{
    public int x = x, y = y;

    public static Vector2Int zero => new(0, 0);
    public static Vector2Int one => new(1, 1);
    public static Vector2Int up => new(0, 1);
    public static Vector2Int down => new(0, -1);
    public static Vector2Int left => new(-1, 0);
    public static Vector2Int right => new(1, 0);

    public readonly int sqrMagnitude => x * x + y * y;
    public readonly float magnitude => MathF.Sqrt(sqrMagnitude);

    public static float Distance(Vector2Int a, Vector2Int b) => (a - b).magnitude;
    public static Vector2Int RoundToInt(Vector2 v) => new(Mathf.RoundToInt(v.x), Mathf.RoundToInt(v.y));
    public static Vector2Int FloorToInt(Vector2 v) => new(Mathf.FloorToInt(v.x), Mathf.FloorToInt(v.y));
    public static Vector2Int CeilToInt(Vector2 v) => new(Mathf.CeilToInt(v.x), Mathf.CeilToInt(v.y));

    public static Vector2Int operator +(Vector2Int a, Vector2Int b) => new(a.x + b.x, a.y + b.y);
    public static Vector2Int operator -(Vector2Int a, Vector2Int b) => new(a.x - b.x, a.y - b.y);
    public static Vector2Int operator -(Vector2Int a) => new(-a.x, -a.y);
    public static Vector2Int operator *(Vector2Int a, int b) => new(a.x * b, a.y * b);
    public static bool operator ==(Vector2Int a, Vector2Int b) => a.Equals(b);
    public static bool operator !=(Vector2Int a, Vector2Int b) => !a.Equals(b);
    public static implicit operator Vector2(Vector2Int v) => new(v.x, v.y);
    public static explicit operator Vector3Int(Vector2Int v) => new(v.x, v.y, 0);

    public readonly bool Equals(Vector2Int other) => x == other.x && y == other.y;
    public override readonly bool Equals(object other) => other is Vector2Int vector && Equals(vector);
    public override readonly int GetHashCode() => HashCode.Combine(x, y);
    public override readonly string ToString() => $"({x}, {y})";
}

[Serializable]
public struct Vector3Int(int x, int y, int z = 0) : IEquatable<Vector3Int>
{
    public int x = x, y = y, z = z;

    public static Vector3Int zero => new(0, 0, 0);
    public static Vector3Int one => new(1, 1, 1);
    public static Vector3Int up => new(0, 1, 0);
    public static Vector3Int down => new(0, -1, 0);
    public static Vector3Int left => new(-1, 0, 0);
    public static Vector3Int right => new(1, 0, 0);
    public static Vector3Int forward => new(0, 0, 1);
    public static Vector3Int back => new(0, 0, -1);

    public readonly int sqrMagnitude => x * x + y * y + z * z;
    public readonly float magnitude => MathF.Sqrt(sqrMagnitude);

    public static float Distance(Vector3Int a, Vector3Int b) => (a - b).magnitude;
    public static Vector3Int RoundToInt(Vector3 v) => new(Mathf.RoundToInt(v.x), Mathf.RoundToInt(v.y), Mathf.RoundToInt(v.z));
    public static Vector3Int FloorToInt(Vector3 v) => new(Mathf.FloorToInt(v.x), Mathf.FloorToInt(v.y), Mathf.FloorToInt(v.z));
    public static Vector3Int CeilToInt(Vector3 v) => new(Mathf.CeilToInt(v.x), Mathf.CeilToInt(v.y), Mathf.CeilToInt(v.z));

    public static Vector3Int operator +(Vector3Int a, Vector3Int b) => new(a.x + b.x, a.y + b.y, a.z + b.z);
    public static Vector3Int operator -(Vector3Int a, Vector3Int b) => new(a.x - b.x, a.y - b.y, a.z - b.z);
    public static Vector3Int operator -(Vector3Int a) => new(-a.x, -a.y, -a.z);
    public static Vector3Int operator *(Vector3Int a, int b) => new(a.x * b, a.y * b, a.z * b);
    public static bool operator ==(Vector3Int a, Vector3Int b) => a.Equals(b);
    public static bool operator !=(Vector3Int a, Vector3Int b) => !a.Equals(b);
    public static implicit operator Vector3(Vector3Int v) => new(v.x, v.y, v.z);
    public static explicit operator Vector2Int(Vector3Int v) => new(v.x, v.y);

    public readonly bool Equals(Vector3Int other) => (x, y, z) == (other.x, other.y, other.z);
    public override readonly bool Equals(object other) => other is Vector3Int vector && Equals(vector);
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z);
    public override readonly string ToString() => $"({x}, {y}, {z})";
}
