using System;
using RealEngine;

namespace UnityEngine;

/// <summary>
/// The line between scripts from Unity and the engine. Both have X to the right
/// and Y up, but in Unity forward is +Z and in this engine it is -Z. So Z
/// changes its sign on the way, in both directions, and scripts notice nothing:
/// "ten behind the player" is still <c>new Vector3(0, 0, -10)</c>.
/// </summary>
public static class Mirror
{
    /// <summary>A place, direction or speed for the engine's own functions.</summary>
    public static Vector ToEngine(this Vector3 v) => new(v.x, v.y, -v.z);
    /// <summary>A place, direction or speed from the engine's own functions.</summary>
    public static Vector3 ToUnity(this Vector v) => new(v.X, v.Y, -v.Z);

    /// <summary>
    /// Angles, turning speeds and torques. In a mirror, turning around X and Y
    /// goes the other way, and around Z it stays the same.
    /// </summary>
    public static Vector AnglesToEngine(this Vector3 v) => new(-v.x, -v.y, v.z);
    public static Vector3 AnglesToUnity(this Vector v) => new(-v.X, -v.Y, v.Z);
    public static Vector AnglesToEngine(this Quaternion turn) => turn.eulerAngles.AnglesToEngine();
}

[Serializable]
public struct Quaternion(float x, float y, float z, float w) : IEquatable<Quaternion>
{
    public float x = x, y = y, z = z, w = w;

    public static Quaternion identity => new(0, 0, 0, 1);

    public float this[int index] => index switch { 0 => x, 1 => y, 2 => z, 3 => w, _ => throw new IndexOutOfRangeException() };

    /// <summary>In degrees from 0 to 360. Turns around Z first, then X, then Y.</summary>
    public Vector3 eulerAngles
    {
        readonly get
        {
            var (a, b, c, d) = ((double)x, (double)y, (double)z, (double)w);
            var length = Math.Sqrt(a * a + b * b + c * c + d * d);
            if (length < 1e-9)
                return Vector3.zero;
            (a, b, c, d) = (a / length, b / length, c / length, d / length);
            var sine = 2 * (a * d - b * c);
            if (Math.Abs(sine) > 0.9999999)
                // Straight up or down, Y and Z turn around the same axis.
                return Degrees(Math.CopySign(Math.PI / 2, sine), Math.Atan2(2 * (b * d - a * c), 1 - 2 * (b * b + c * c)), 0);
            return Degrees(
                Math.Asin(sine),
                Math.Atan2(2 * (a * c + b * d), 1 - 2 * (a * a + b * b)),
                Math.Atan2(2 * (a * b + c * d), 1 - 2 * (a * a + c * c)));
        }
        set => this = Euler(value);
    }

    static Vector3 Degrees(double x, double y, double z)
    {
        static float Part(double angle)
        {
            var degrees = (float)(angle * 180 / Math.PI);
            // Not 360 for something tiny below zero.
            return degrees < -1e-4f ? degrees + 360 : MathF.Max(degrees, 0);
        }
        return new Vector3(Part(x), Part(y), Part(z));
    }

    public readonly Quaternion normalized
    {
        get
        {
            var length = MathF.Sqrt(Dot(this, this));
            return length < 1e-9f ? identity : new(x / length, y / length, z / length, w / length);
        }
    }

    public void Normalize() => this = normalized;
    public void Set(float newX, float newY, float newZ, float newW) => (x, y, z, w) = (newX, newY, newZ, newW);
    public void SetLookRotation(Vector3 forward, Vector3? up = null) => this = LookRotation(forward, up);
    public void SetFromToRotation(Vector3 from, Vector3 to) => this = FromToRotation(from, to);

    public static Quaternion Normalize(Quaternion a) => a.normalized;
    public static Quaternion Euler(Vector3 degrees) => Euler(degrees.x, degrees.y, degrees.z);
    public static Quaternion Euler(float x, float y, float z) =>
        AngleAxis(y, Vector3.up) * AngleAxis(x, Vector3.right) * AngleAxis(z, Vector3.forward);

    public static Quaternion AngleAxis(float degrees, Vector3 axis)
    {
        axis = axis.normalized;
        if (axis.sqrMagnitude == 0)
            return identity;
        var (sine, cosine) = MathF.SinCos(degrees * Mathf.Deg2Rad / 2);
        return new Quaternion(axis.x * sine, axis.y * sine, axis.z * sine, cosine);
    }

    public readonly void ToAngleAxis(out float angle, out Vector3 axis)
    {
        var turn = normalized;
        angle = 2 * MathF.Acos(Math.Clamp(turn.w, -1, 1)) * Mathf.Rad2Deg;
        axis = new Vector3(turn.x, turn.y, turn.z).normalized;
        if (axis.sqrMagnitude == 0)
            axis = Vector3.right;
    }

    /// <summary>The rotation of something that looks this way.</summary>
    public static Quaternion LookRotation(Vector3 forward, Vector3? up = null)
    {
        forward = forward.normalized;
        if (forward.sqrMagnitude == 0)
            return identity;
        var right = Vector3.Cross(up ?? Vector3.up, forward);
        if (right.sqrMagnitude < 1e-10f)
            // Straight up or down: any side will do.
            return FromToRotation(Vector3.forward, forward);
        right = right.normalized;
        return FromAxes(right, Vector3.Cross(forward, right), forward);
    }

    static Quaternion FromAxes(Vector3 r, Vector3 u, Vector3 f)
    {
        var trace = r.x + u.y + f.z;
        Quaternion turn;
        if (trace > 0)
        {
            var s = MathF.Sqrt(trace + 1) * 2;
            turn = new((u.z - f.y) / s, (f.x - r.z) / s, (r.y - u.x) / s, s / 4);
        }
        else if (r.x > u.y && r.x > f.z)
        {
            var s = MathF.Sqrt(1 + r.x - u.y - f.z) * 2;
            turn = new(s / 4, (u.x + r.y) / s, (f.x + r.z) / s, (u.z - f.y) / s);
        }
        else if (u.y > f.z)
        {
            var s = MathF.Sqrt(1 + u.y - r.x - f.z) * 2;
            turn = new((u.x + r.y) / s, s / 4, (f.y + u.z) / s, (f.x - r.z) / s);
        }
        else
        {
            var s = MathF.Sqrt(1 + f.z - r.x - u.y) * 2;
            turn = new((f.x + r.z) / s, (f.y + u.z) / s, s / 4, (r.y - u.x) / s);
        }
        return turn.normalized;
    }

    public static Quaternion FromToRotation(Vector3 from, Vector3 to)
    {
        (from, to) = (from.normalized, to.normalized);
        var dot = Vector3.Dot(from, to);
        if (dot < -0.99999f)
        {
            var side = Vector3.Cross(from, MathF.Abs(from.y) < 0.9f ? Vector3.up : Vector3.right);
            return AngleAxis(180, side);
        }
        var cross = Vector3.Cross(from, to);
        return new Quaternion(cross.x, cross.y, cross.z, 1 + dot).normalized;
    }

    public static Quaternion Inverse(Quaternion a) => new(-a.x, -a.y, -a.z, a.w);
    public static float Dot(Quaternion a, Quaternion b) => a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;

    public static float Angle(Quaternion a, Quaternion b)
    {
        // Exact for small angles too, unlike the arc cosine.
        var way = Inverse(a) * b;
        var sine = new Vector3(way.x, way.y, way.z).magnitude;
        return 2 * MathF.Atan2(sine, MathF.Abs(way.w)) * Mathf.Rad2Deg;
    }

    public static Quaternion Lerp(Quaternion a, Quaternion b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));

    public static Quaternion LerpUnclamped(Quaternion a, Quaternion b, float t)
    {
        var sign = Dot(a, b) < 0 ? -1 : 1;
        float Mix(float from, float to) => from + (to * sign - from) * t;
        return new Quaternion(Mix(a.x, b.x), Mix(a.y, b.y), Mix(a.z, b.z), Mix(a.w, b.w)).normalized;
    }

    public static Quaternion Slerp(Quaternion a, Quaternion b, float t) => SlerpUnclamped(a, b, Mathf.Clamp01(t));

    public static Quaternion SlerpUnclamped(Quaternion a, Quaternion b, float t)
    {
        var dot = Dot(a, b);
        if (dot < 0)
            (b, dot) = (new(-b.x, -b.y, -b.z, -b.w), -dot);
        if (dot > 0.9995f)
            return LerpUnclamped(a, b, t);
        var angle = MathF.Acos(dot);
        var (from, to) = (MathF.Sin((1 - t) * angle), MathF.Sin(t * angle));
        return new Quaternion(
            a.x * from + b.x * to, a.y * from + b.y * to,
            a.z * from + b.z * to, a.w * from + b.w * to).normalized;
    }

    public static Quaternion RotateTowards(Quaternion from, Quaternion to, float maxDegrees)
    {
        var angle = Angle(from, to);
        return angle <= maxDegrees || angle == 0 ? to : SlerpUnclamped(from, to, maxDegrees / angle);
    }

    /// <summary>First the right one, then the left one.</summary>
    public static Quaternion operator *(Quaternion a, Quaternion b) => new(
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y + a.y * b.w + a.z * b.x - a.x * b.z,
        a.w * b.z + a.z * b.w + a.x * b.y - a.y * b.x,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z);

    public static Vector3 operator *(Quaternion turn, Vector3 point)
    {
        var axis = new Vector3(turn.x, turn.y, turn.z);
        var side = Vector3.Cross(axis, point) * 2;
        return point + side * turn.w + Vector3.Cross(axis, side);
    }

    public static bool operator ==(Quaternion a, Quaternion b) => Dot(a, b) > 0.999999f;
    public static bool operator !=(Quaternion a, Quaternion b) => !(a == b);

    public readonly bool Equals(Quaternion other) => (x, y, z, w).Equals((other.x, other.y, other.z, other.w));
    public override readonly bool Equals(object other) => other is Quaternion turn && Equals(turn);
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z, w);
    public override readonly string ToString() => Shown.Of("F5", x, y, z, w);
}
