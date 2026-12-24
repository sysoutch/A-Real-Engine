using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine;

/// <summary>
/// The base of scripts from Unity. The engine finds <c>Start</c>,
/// <c>Update</c>, <c>OnTriggerEnter</c> and the others by their names, also
/// private ones. Everything else that the engine can do is there too, for
/// example <c>Entity.Play("run")</c> or <c>Audio.Play("coin")</c>.
/// </summary>
public class MonoBehaviour : Behaviour
{
    internal State State;
    bool isEnabled = true;
    readonly List<Later> later = [];
    List<Coroutine> coroutines = [];

    // Two scripts of one type on one object are not the same.
    internal override object Identity => this;
    internal override bool Alive => State is { Removed: true } ? false : base.Alive;

    public override bool enabled
    {
        get => isEnabled;
        set
        {
            if (isEnabled == value)
                return;
            isEnabled = value;
            if (State is { } state)
                Host.Now.ShowEnabled(state);
        }
    }

    public bool useGUILayout { get; set; }
    public static void print(object message) => Debug.Log(message);

    // ------------------------------------------------------------- coroutines

    /// <summary>Runs a function that can wait, with <c>yield return new WaitForSeconds(1)</c>.</summary>
    public Coroutine StartCoroutine(IEnumerator routine)
    {
        ArgumentNullException.ThrowIfNull(routine);
        var made = new Coroutine(routine);
        coroutines.Add(made);
        made.Step(Coroutine.Moment.Start);
        return made;
    }

    public Coroutine StartCoroutine(string methodName, object value = null)
    {
        var routine = Messages.Call(this, methodName, value == null ? [] : [value]) as IEnumerator
            ?? throw new ScriptException($"there is no function `{methodName}` that returns an IEnumerator");
        var made = StartCoroutine(routine);
        made.Name = methodName;
        return made;
    }

    public void StopCoroutine(Coroutine routine) => routine?.Stop();
    public void StopCoroutine(IEnumerator routine) => coroutines.Find(one => one.Routine == routine)?.Stop();
    public void StopCoroutine(string methodName) => coroutines.Where(one => one.Name == methodName).ToList().ForEach(one => one.Stop());
    public void StopAllCoroutines() => coroutines.ToList().ForEach(one => one.Stop());

    internal void RunCoroutines(Coroutine.Moment moment)
    {
        if (coroutines.Count == 0)
            return;
        // New ones have done their first step already, and go on next time.
        foreach (var one in coroutines.ToArray())
            one.Step(moment);
        coroutines = coroutines.Where(one => !one.IsDone).ToList();
    }

    // -------------------------------------------------------------- functions

    sealed class Later
    {
        public string Name;
        public float Left;
        public float Repeat;
    }

    public void Invoke(string methodName, float time) => later.Add(new Later { Name = methodName, Left = time });
    public void InvokeRepeating(string methodName, float time, float repeatRate) =>
        later.Add(new Later { Name = methodName, Left = time, Repeat = repeatRate });
    public void CancelInvoke() => later.Clear();
    public void CancelInvoke(string methodName) => later.RemoveAll(one => one.Name == methodName);
    public bool IsInvoking() => later.Count > 0;
    public bool IsInvoking(string methodName) => later.Exists(one => one.Name == methodName);

    /// <summary>What an older version of this script had, without telling anybody.</summary>
    internal void Take(MonoBehaviour old, bool withPlans = true)
    {
        isEnabled = old.isEnabled;
        if (!withPlans)
            return;
        later.AddRange(old.later);
    }

    internal void RunLater(float delta)
    {
        foreach (var one in later.ToArray())
        {
            one.Left -= delta;
            if (one.Left > 0 || !later.Contains(one))
                continue;
            if (one.Repeat > 0)
                // After a long frame, skip what was missed.
                one.Left = MathF.Max(one.Left + one.Repeat, 0);
            else
                later.Remove(one);
            if (!Messages.Has(GetType(), one.Name))
                throw new ScriptException($"there is no function `{one.Name}` to invoke");
            Messages.Call(this, one.Name);
        }
    }
}

public class YieldInstruction;

/// <summary>Scaled with <see cref="Time.timeScale"/>.</summary>
public sealed class WaitForSeconds(float seconds) : YieldInstruction
{
    internal readonly float Seconds = seconds;
}
public sealed class WaitForFixedUpdate : YieldInstruction;
public sealed class WaitForEndOfFrame : YieldInstruction;

/// <summary>Goes on in the first frame in which <see cref="keepWaiting"/> is false.</summary>
public abstract class CustomYieldInstruction : IEnumerator
{
    public abstract bool keepWaiting { get; }
    public object Current => null;
    public bool MoveNext() => keepWaiting;
    public virtual void Reset() { }
}
public sealed class WaitForSecondsRealtime(float time) : CustomYieldInstruction
{
    readonly float end = Time.realtimeSinceStartup + time;
    public override bool keepWaiting => Time.realtimeSinceStartup < end;
}
public sealed class WaitUntil(Func<bool> predicate) : CustomYieldInstruction
{
    public override bool keepWaiting => !predicate();
}
public sealed class WaitWhile(Func<bool> predicate) : CustomYieldInstruction
{
    public override bool keepWaiting => predicate();
}

public class AsyncOperation : YieldInstruction
{
    internal Func<bool> Done = () => true;
    internal Func<float> Part = () => 1;
    public bool isDone => Done();
    public float progress => Part();
    [Obsolete("The scene is shown when it is loaded. Use Loading.Start early, and SceneManager.LoadScene when it is time.", true)]
    public bool allowSceneActivation { get; set; }
}

/// <summary>A function that waits, started with <see cref="MonoBehaviour.StartCoroutine(IEnumerator)"/>.</summary>
public sealed class Coroutine : YieldInstruction
{
    internal enum Moment { Start, Update, Fixed, End }

    internal readonly IEnumerator Routine;
    internal string Name;
    readonly Stack<IEnumerator> steps = new();
    Moment wanted = Moment.Update;
    float left;
    Func<bool> waits;
    /// <summary>The frame and the step of physics in which it ran last.</summary>
    int frame, step;

    internal Coroutine(IEnumerator routine) => steps.Push(Routine = routine);

    internal bool IsDone => steps.Count == 0;
    internal void Stop() => steps.Clear();

    internal void Step(Moment moment)
    {
        if (IsDone || moment != Moment.Start && moment != wanted)
            return;
        if (moment == Moment.Update && frame == Host.Now.Frames || moment == Moment.Fixed && step == Host.Now.Steps)
            return;
        if (moment == Moment.Update && left > 0 && (left -= Time.deltaTime) > 0)
            return;
        if (waits?.Invoke() == true)
            return;
        (left, waits, wanted) = (0, null, Moment.Update);
        (frame, step) = (Host.Now.Frames, Host.Now.Steps);
        while (steps.TryPeek(out var top))
        {
            if (!top.MoveNext())
            {
                // It may have stopped itself meanwhile.
                if (steps.TryPeek(out var still) && still == top)
                    steps.Pop();
                continue;
            }
            if (IsDone)
                return;
            switch (top.Current)
            {
                case WaitForSeconds wait:
                    left = wait.Seconds;
                    return;
                case WaitForFixedUpdate:
                    wanted = Moment.Fixed;
                    return;
                case WaitForEndOfFrame:
                    wanted = Moment.End;
                    return;
                case Coroutine other:
                    if (other.IsDone)
                        continue;
                    waits = () => !other.IsDone;
                    return;
                case AsyncOperation operation:
                    waits = () => !operation.isDone;
                    return;
                case IEnumerator inner:
                    steps.Push(inner);
                    continue;
                // Anything else, such as null or 0, waits for the next frame.
                default:
                    return;
            }
        }
    }
}
