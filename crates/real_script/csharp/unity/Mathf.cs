using System;

namespace UnityEngine;

public static class Mathf
{
    public const float PI = MathF.PI;
    public const float Infinity = float.PositiveInfinity;
    public const float NegativeInfinity = float.NegativeInfinity;
    public const float Deg2Rad = PI / 180;
    public const float Rad2Deg = 180 / PI;
    public const float Epsilon = float.Epsilon;

    public static float Abs(float a) => MathF.Abs(a);
    public static int Abs(int a) => Math.Abs(a);
    public static float Sign(float a) => a >= 0 ? 1 : -1;
    public static float Sin(float a) => MathF.Sin(a);
    public static float Cos(float a) => MathF.Cos(a);
    public static float Tan(float a) => MathF.Tan(a);
    public static float Asin(float a) => MathF.Asin(a);
    public static float Acos(float a) => MathF.Acos(a);
    public static float Atan(float a) => MathF.Atan(a);
    public static float Atan2(float y, float x) => MathF.Atan2(y, x);
    public static float Sqrt(float a) => MathF.Sqrt(a);
    public static float Pow(float a, float power) => MathF.Pow(a, power);
    public static float Exp(float a) => MathF.Exp(a);
    public static float Log(float a) => MathF.Log(a);
    public static float Log(float a, float based) => MathF.Log(a, based);
    public static float Log10(float a) => MathF.Log10(a);
    public static float Ceil(float a) => MathF.Ceiling(a);
    public static float Floor(float a) => MathF.Floor(a);
    public static float Round(float a) => MathF.Round(a);
    public static int CeilToInt(float a) => (int)MathF.Ceiling(a);
    public static int FloorToInt(float a) => (int)MathF.Floor(a);
    public static int RoundToInt(float a) => (int)MathF.Round(a);

    public static float Min(float a, float b) => MathF.Min(a, b);
    public static int Min(int a, int b) => Math.Min(a, b);
    public static float Min(params float[] all) => all.Length == 0 ? 0 : System.Linq.Enumerable.Min(all);
    public static int Min(params int[] all) => all.Length == 0 ? 0 : System.Linq.Enumerable.Min(all);
    public static float Max(float a, float b) => MathF.Max(a, b);
    public static int Max(int a, int b) => Math.Max(a, b);
    public static float Max(params float[] all) => all.Length == 0 ? 0 : System.Linq.Enumerable.Max(all);
    public static int Max(params int[] all) => all.Length == 0 ? 0 : System.Linq.Enumerable.Max(all);

    public static float Clamp(float a, float low, float high) => a < low ? low : a > high ? high : a;
    public static int Clamp(int a, int low, int high) => a < low ? low : a > high ? high : a;
    public static float Clamp01(float a) => Clamp(a, 0, 1);

    public static float Lerp(float a, float b, float t) => a + (b - a) * Clamp01(t);
    public static float LerpUnclamped(float a, float b, float t) => a + (b - a) * t;
    public static float LerpAngle(float a, float b, float t) => a + DeltaAngle(a, b) * Clamp01(t);
    public static float InverseLerp(float a, float b, float value) => a == b ? 0 : Clamp01((value - a) / (b - a));
    public static float SmoothStep(float a, float b, float t)
    {
        t = Clamp01(t);
        return a + (b - a) * (t * t * (3 - 2 * t));
    }

    public static float MoveTowards(float from, float to, float step) =>
        MathF.Abs(to - from) <= step ? to : from + Sign(to - from) * step;
    public static float MoveTowardsAngle(float from, float to, float step)
    {
        var way = DeltaAngle(from, to);
        return MathF.Abs(way) <= step ? to : MoveTowards(from, from + way, step);
    }

    public static float Repeat(float a, float length) => Clamp(a - MathF.Floor(a / length) * length, 0, length);
    public static float PingPong(float a, float length) => length - MathF.Abs(Repeat(a, length * 2) - length);
    public static float DeltaAngle(float from, float to)
    {
        var way = Repeat(to - from, 360);
        return way > 180 ? way - 360 : way;
    }

    public static bool Approximately(float a, float b) =>
        MathF.Abs(b - a) < MathF.Max(1e-6f * MathF.Max(MathF.Abs(a), MathF.Abs(b)), Epsilon * 8);

    /// <summary>
    /// A spring that never swings over its aim, solved exactly for each step.
    /// </summary>
    public static float SmoothDamp(float from, float to, ref float velocity, float time,
        float maxSpeed = Infinity, float? deltaTime = null)
    {
        var step = deltaTime ?? Time.deltaTime;
        if (step <= 0)
            return from;
        var speed = 2 / MathF.Max(time, 1e-4f);
        var way = Clamp(from - to, -maxSpeed / speed, maxSpeed / speed);
        var rest = from - way;
        var fade = MathF.Exp(-speed * step);
        var push = (velocity + speed * way) * step;
        velocity = (velocity - speed * push) * fade;
        var next = rest + (way + push) * fade;
        if (to - from > 0 == next > to)
        {
            next = to;
            velocity = 0;
        }
        return next;
    }

    public static float SmoothDampAngle(float from, float to, ref float velocity, float time,
        float maxSpeed = Infinity, float? deltaTime = null) =>
        SmoothDamp(from, from + DeltaAngle(from, to), ref velocity, time, maxSpeed, deltaTime);

    public static bool IsPowerOfTwo(int a) => a > 0 && (a & (a - 1)) == 0;
    public static int NextPowerOfTwo(int a) => (int)System.Numerics.BitOperations.RoundUpToPowerOf2((uint)Math.Max(a, 0));

    /// <summary>Even hills from 0 to 1. Not the same numbers as in Unity.</summary>
    public static float PerlinNoise(float x, float y)
    {
        var (left, low) = (MathF.Floor(x), MathF.Floor(y));
        var (a, b) = (x - left, y - low);
        static float Corner(float column, float row, float x, float y)
        {
            var hash = unchecked((uint)(int)column * 374761393u + (uint)(int)row * 668265263u);
            hash = unchecked((hash ^ hash >> 13) * 1274126177u);
            var (sine, cosine) = MathF.SinCos((hash ^ hash >> 16) % 4096 * (2 * PI / 4096));
            return x * cosine + y * sine;
        }
        static float Ease(float t) => t * t * t * (t * (t * 6 - 15) + 10);
        var bottom = LerpUnclamped(Corner(left, low, a, b), Corner(left + 1, low, a - 1, b), Ease(a));
        var top = LerpUnclamped(Corner(left, low + 1, a, b - 1), Corner(left + 1, low + 1, a - 1, b - 1), Ease(a));
        return Clamp01(LerpUnclamped(bottom, top, Ease(b)) * 0.7f + 0.5f);
    }

    public static float GammaToLinearSpace(float a) => a <= 0.04045f ? a / 12.92f : MathF.Pow((a + 0.055f) / 1.055f, 2.4f);
    public static float LinearToGammaSpace(float a) => a <= 0.0031308f ? a * 12.92f : 1.055f * MathF.Pow(a, 1 / 2.4f) - 0.055f;
}

public static class Random
{
    [ThreadStatic] static System.Random random;
    static System.Random Source => random ??= new System.Random();

    /// <summary>From 0 to 1.</summary>
    public static float value => Source.NextSingle();
    /// <summary>Can be <paramref name="high"/> too.</summary>
    public static float Range(float low, float high) => low + (high - low) * value;
    /// <summary>Never gives <paramref name="high"/>.</summary>
    public static int Range(int low, int high) =>
        low == high ? low : low < high ? Source.Next(low, high) : Source.Next(high + 1, low + 1);

    public static void InitState(int seed) => random = new System.Random(seed);

    public static Vector2 insideUnitCircle
    {
        get
        {
            var (sine, cosine) = MathF.SinCos(value * 2 * MathF.PI);
            return new Vector2(cosine, sine) * MathF.Sqrt(value);
        }
    }

    public static Vector3 onUnitSphere
    {
        get
        {
            var height = Range(-1f, 1f);
            var (sine, cosine) = MathF.SinCos(value * 2 * MathF.PI);
            var wide = MathF.Sqrt(1 - height * height);
            return new Vector3(cosine * wide, height, sine * wide);
        }
    }

    public static Vector3 insideUnitSphere => onUnitSphere * MathF.Cbrt(value);
    public static Quaternion rotation => Quaternion.AngleAxis(value * 360, onUnitSphere)
        * Quaternion.FromToRotation(Vector3.up, onUnitSphere);
    public static Quaternion rotationUniform => rotation;

    public static Color ColorHSV(float hueMin = 0, float hueMax = 1, float saturationMin = 0, float saturationMax = 1,
        float valueMin = 0, float valueMax = 1) =>
        Color.HSVToRGB(Range(hueMin, hueMax), Range(saturationMin, saturationMax), Range(valueMin, valueMax));
}
