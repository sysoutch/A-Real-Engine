using System;
using System.Collections;
using System.Collections.Generic;
using RealEngine.Internal;

namespace RealEngine;

/// <summary>
/// The base of every script. The class needs the name of its file: a script in
/// "scripts/BigEnemy.cs" is called <c>BigEnemy</c>. Its public fields can be
/// changed in the inspector.
/// </summary>
public abstract class Script
{
    /// <summary>The object that this script belongs to. Not set yet in constructors.</summary>
    public Entity Entity { get; internal set; }

    internal List<Timer> Timers = [];

    /// <summary>Once, before the first update.</summary>
    public virtual void Start() { }
    /// <summary>Every frame, with the seconds since the last one.</summary>
    public virtual void Update(float dt) { }
    /// <summary>60 times a second, before each physics step. Move physics objects here.</summary>
    public virtual void FixedUpdate(float dt) { }
    /// <summary>Something started touching this object, or entered its sensor.</summary>
    public virtual void OnTouch(Entity other) { }
    public virtual void OnLeave(Entity other) { }
    /// <summary>The object came to the goal of <see cref="Entity.WalkTo(Vector, float?)"/>, or to what its NavAgent follows.</summary>
    public virtual void OnArrive() { }
    /// <summary>A button of the interface was pressed: this object, or one inside of it.</summary>
    public virtual void OnClick(Entity button) { }
    /// <summary>The player moved a slider.</summary>
    public virtual void OnChange(Entity bar, float value) { }
    /// <summary>The player turned a switch, a checkbox or a tab on or off.</summary>
    public virtual void OnToggle(Entity part, bool on) { }
    /// <summary>The player chose another option, counted from 0.</summary>
    public virtual void OnChoose(Entity part, int index, string text) { }
    /// <summary>The player changed the text of a field.</summary>
    public virtual void OnType(Entity field, string text) { }
    /// <summary>The player ended writing with Enter.</summary>
    public virtual void OnSubmit(Entity field, string text) { }
    /// <summary>The player closed a window.</summary>
    public virtual void OnClose(Entity window) { }
    /// <summary>An animation that does not repeat is over.</summary>
    public virtual void OnAnimationEnd(string name) { }
    /// <summary>The script was changed while the game runs. Its timers have ended, so start them again here.</summary>
    public virtual void Reloaded() { }

    /// <summary>Calls a function once, after some seconds.</summary>
    public Timer After(float seconds, Action run) => Add(new Timer { Left = seconds, Action = run });
    /// <summary>Calls a function again and again.</summary>
    public Timer Every(float seconds, Action run) => Add(new Timer { Left = seconds, Repeat = seconds, Action = run });

    /// <summary>
    /// Runs a function that can wait: <c>yield return 0.5f</c> waits half a
    /// second, and <c>yield return null</c> until the next frame.
    /// </summary>
    public Timer Run(IEnumerator steps)
    {
        var timer = new Timer { Steps = new Stack<IEnumerator>() };
        timer.Steps.Push(steps);
        return Add(timer);
    }

    /// <summary>
    /// Calls a function every frame with a number that goes from 0 to 1. The
    /// ease is "smooth", "linear", "in", "out", "back" or "bounce".
    /// </summary>
    public Timer Tween(float seconds, Action<float> run, string ease = "smooth", Action done = null) =>
        Add(new Timer { Seconds = seconds, Tween = run, Ease = Easing(ease), Action = done });

    Timer Add(Timer timer)
    {
        Timers.Add(timer);
        return timer;
    }

    static Func<float, float> Easing(string name) => name switch
    {
        "smooth" => t => t * t * (3 - 2 * t),
        "linear" => t => t,
        "in" => t => t * t * t,
        "out" => t => 1 - MathF.Pow(1 - t, 3),
        "back" => t => 1 + 2.7f * MathF.Pow(t - 1, 3) + 1.7f * MathF.Pow(t - 1, 2),
        "bounce" => Bounce,
        _ => throw new ScriptException($"there is no ease named `{name}`"),
    };

    static float Bounce(float t)
    {
        ReadOnlySpan<(float, float, float)> steps = [(1, 0, 0), (2, 1.5f, 0.75f), (2.5f, 2.25f, 0.9375f), (2.75f, 2.625f, 0.984375f)];
        foreach (var (end, middle, height) in steps)
        {
            var rest = t - middle / 2.75f;
            if (t <= end / 2.75f)
                return 7.5625f * rest * rest + height;
        }
        return 1;
    }

    internal void RunTimers(float delta)
    {
        if (Timers.Count == 0)
            return;
        var timers = Timers;
        // New ones are added to a fresh list meanwhile, and start next frame.
        Timers = [];
        var kept = new List<Timer>();
        foreach (var timer in timers)
            if (timer.Step(delta))
                kept.Add(timer);
        kept.AddRange(Timers);
        Timers = kept;
    }
}

/// <summary>Something that a script does later.</summary>
public sealed class Timer
{
    internal float Left, Seconds, Passed;
    internal float? Repeat;
    internal Action Action;
    internal Action<float> Tween;
    internal Func<float, float> Ease;
    internal Stack<IEnumerator> Steps;
    bool cancelled;

    public void Cancel() => cancelled = true;

    /// <summary>Returns whether it goes on.</summary>
    internal bool Step(float delta)
    {
        if (cancelled)
            return false;
        if (Tween != null)
        {
            Passed += delta;
            var over = Passed >= Seconds;
            Tween(over ? 1 : Ease(Passed / Seconds));
            if (over && !cancelled)
                Action?.Invoke();
            return !over && !cancelled;
        }
        Left -= delta;
        if (Left > 0)
            return true;
        if (Steps != null)
            return Go() && !cancelled;
        Action();
        // After a long frame, skip what was missed.
        Left = MathF.Max(Left + Repeat.GetValueOrDefault(), 0);
        return Repeat != null && !cancelled;
    }

    bool Go()
    {
        while (Steps.TryPeek(out var top))
        {
            if (!top.MoveNext())
            {
                Steps.Pop();
                continue;
            }
            switch (top.Current)
            {
                case null:
                    Left = 0;
                    return true;
                case IEnumerator inner:
                    Steps.Push(inner);
                    continue;
                case float or double or int:
                    Left = Convert.ToSingle(top.Current);
                    return true;
                default:
                    throw new ScriptException("`yield return` needs seconds, null or another such function");
            }
        }
        return false;
    }
}
