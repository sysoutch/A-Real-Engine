// How the engine runs scripts from Unity: the order of Awake, OnEnable, Start,
// Update and the others, and what happens between them.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Reflection;
using UnityEngine;
using UnityEngine.Events;
using UnityEngine.EventSystems;
using Mind = UnityEngine.MonoBehaviour;
using Thing = UnityEngine.Object;

namespace RealEngine.Internal;

sealed partial class State
{
    /// <summary>A script from Unity, or null.</summary>
    public Mind Body => Self as Mind;
    /// <summary>Set if a script added this one with AddComponent.</summary>
    public Type Added;
    /// <summary>How far it is: its fields name objects, Awake ran, OnEnable ran, OnDestroy ran.</summary>
    public bool Connected, Awoken, Shown, Removed;
}

public sealed unsafe partial class Host
{
    internal static Host Now => Current;

    // What the types in UnityEngine keep for each world.
    internal readonly Dictionary<(Type, string), MethodInfo> Found = [];
    internal readonly Dictionary<ulong, string> Tags = [];
    /// <summary>Components that are switched off, with their values.</summary>
    internal readonly Dictionary<(ulong, string), Data> Off = [];
    /// <summary>How fast agents turned before a script took that over, in radians per second.</summary>
    internal readonly Dictionary<ulong, float> Turning = [];
    internal readonly Dictionary<(ulong, string), float> Animated = [];
    internal readonly Dictionary<ulong, (float, float)> Ends = [];
    internal UnityEngine.Vector2 Axes;
    internal UnityEngine.Vector3 Gravity = new(0, -9.81f, 0);
    internal float Speed = 1, RealDelta, SceneStart;
    internal int Frames, Steps;
    internal bool InFixed, PrefsChanged;
    internal Dictionary<string, Data> Prefs;

    readonly Stopwatch clock = Stopwatch.StartNew();
    internal float RealTime => (float)clock.Elapsed.TotalSeconds;
    float lastTime;

    /// <summary>The object whose script runs at the moment, or null.</summary>
    internal Entity Running => running?.Entity;
    State running;
    HashSet<ulong> resting = [];
    /// <summary>Whether there is any script from Unity, so that others do not pay for them.</summary>
    bool hasBodies;

    internal void LogError(string text) => Ask(ReportOp, out _, running?.File ?? "scripts", text);

    readonly HashSet<string> hinted = [];
    void Hint(string text)
    {
        if (hinted.Add(text))
            Log("Warning: " + text);
    }

    // ----------------------------------------------------------- finding them

    IEnumerable<State> Alive(Entity entity) => StatesOf(entity).ToArray().Where(state => state.Body is { } && !state.Removed);

    internal IEnumerable<object> Bodies(Entity entity, Type type) =>
        StatesOf(entity).ToArray().Where(state => state.Self != null && !state.Removed && type.IsInstanceOfType(state.Self)).Select(state => state.Self);

    /// <summary>All that take part in the game.</summary>
    internal IEnumerable<object> Bodies(Type type) => order.ToArray()
        .Where(state => state.Self != null && !state.Removed && !Rests(state) && type.IsInstanceOfType(state.Self)).Select(state => state.Self);

    bool Rests(State state) => resting.Contains(state.Entity.Id)
        || state.Added != null && !new GameObject(state.Entity).activeInHierarchy;

    /// <summary>Asks the engine which objects are switched off now.</summary>
    internal void LookWhoRests()
    {
        if (Ask(RESTING, out var list))
            Rest(list.List);
    }

    void Rest(List<Data> list)
    {
        resting = list.Select(one => one.Entity.Id).ToHashSet();
        if (!hasBodies)
            return;
        foreach (var state in order.ToArray())
            if (state.Body is { } body && state.Awoken)
            {
                if (state.Shown && Rests(state))
                    body.StopAllCoroutines();
                ShowEnabled(state);
            }
    }

    // ----------------------------------------------------------- waking them up

    /// <summary>Calls OnEnable or OnDisable if that changed.</summary>
    internal void ShowEnabled(State state)
    {
        if (!state.Awoken || state.Removed || state.Failed)
            return;
        var wanted = state.Body.enabled && !Rests(state);
        if (wanted == state.Shown)
            return;
        state.Shown = wanted;
        Tell(state, wanted ? "OnEnable" : "OnDisable");
    }

    void Tell(State state, string name, params object[] values)
    {
        if (state.Body is { } body && !state.Failed && Messages.Has(body.GetType(), name))
            Guard(state, () => Messages.Tell(body, name, values));
    }

    /// <summary>Right after an object was made: Awake and OnEnable of all its scripts.</summary>
    internal void Awaken(Entity entity)
    {
        var states = GameObject.Below(entity, true).SelectMany(Alive).ToArray();
        if (states.Length == 0)
            return;
        LookWhoRests();
        Awaken(states);
    }

    void Awaken(IEnumerable<State> states)
    {
        var news = states.Where(state => state.Body is { } && !state.Awoken && !state.Failed && !Rests(state)).ToArray();
        // First all fields, since one script's Awake may use another script.
        foreach (var state in news)
            Connect(state);
        foreach (var state in news)
        {
            if (state.Awoken || state.Failed)
                continue;
            state.Awoken = true;
            Tell(state, "Awake");
            ShowEnabled(state);
        }
    }

    void Connect(State state)
    {
        if (state.Connected)
            return;
        state.Connected = true;
        Guard(state, () =>
        {
            foreach (var needs in state.Body.GetType().GetCustomAttributes<RequireComponent>(true))
                foreach (var type in needs.Types)
                    if (type != null && state.Body.gameObject.Part(type) == null)
                        state.Body.gameObject.AddComponent(type);
            if (state.Values.Kind != Data.Kinds.Map)
                return;
            foreach (var setting in Setting.Of(state.Body.GetType()))
                if (setting.IsReference && state.Values.Map.TryGetValue(setting.Name, out var name))
                    setting.Write(state.Body, name, state.Entity);
        });
    }

    Mind Prepare(State state, Mind body)
    {
        hasBodies = true;
        (body.Owner, body.State) = (new GameObject(state.Entity), state);
        Setting.Fill(body);
        if (state.Values.Kind == Data.Kinds.Map)
            foreach (var setting in Setting.Of(body.GetType()))
                if (!setting.IsReference && state.Values.Map.TryGetValue(setting.Name, out var value))
                    setting.Write(body, value, state.Entity);
        return body;
    }

    internal Mind AddBody(Entity entity, Type type)
    {
        var states = StatesOf(entity);
        byObject[entity.Id] = states;
        var file = types.FirstOrDefault(pair => pair.Value == type).Key ?? type.Name + ".cs";
        var state = new State { File = file, Entity = entity, Added = type };
        state.Self = Make(state);
        states.Add(state);
        order.Add(state);
        Awaken([state]);
        return state.Body;
    }

    // ------------------------------------------------------------------ copies

    /// <summary>What scripts changed in an object since it was made goes into its copy.</summary>
    internal void CopyValues(Entity from, Entity to)
    {
        var known = new Dictionary<Entity, Entity>();
        Pair(from, to, known);
        var bodies = new Dictionary<object, object>();
        var pairs = new List<(State Old, State New)>();
        foreach (var (old, copy) in known)
        {
            if (Tags.TryGetValue(old.Id, out var tag))
                Tags[copy.Id] = tag;
            foreach (var ((id, key), values) in Off.ToArray())
                if (id == old.Id)
                    Off[(copy.Id, key)] = Part.Join(new Dictionary<string, Data>(), values);
            var (theirs, own) = (StatesOf(old).Where(state => !state.Removed).ToList(), StatesOf(copy));
            byObject[copy.Id] = own;
            foreach (var state in theirs.Where(state => state.Added != null))
            {
                var added = new State { File = state.File, Entity = copy, Added = state.Added };
                added.Self = Make(added);
                own.Add(added);
                order.Add(added);
            }
            var left = own.ToList();
            foreach (var state in theirs)
                if (state.Body is { } body && left.Find(other => other.Body?.GetType() == body.GetType()) is { } next)
                {
                    left.Remove(next);
                    bodies[body] = next.Body;
                    pairs.Add((state, next));
                }
        }
        object Same(object value) => value switch
        {
            Mind body => bodies.GetValueOrDefault(body, body),
            Part { Owner.Prefab: null } part when known.TryGetValue(part.Entity, out var copy) =>
                new GameObject(copy).Part(part.GetType()) ?? value,
            UnityEngine.Transform { Owner.Prefab: null } place when known.TryGetValue(place.Entity, out var copy) => new GameObject(copy).transform,
            GameObject { Prefab: null } whole when known.TryGetValue(whole.Entity, out var copy) => new GameObject(copy),
            _ => value,
        };
        foreach (var (old, next) in pairs)
        {
            Connect(old);
            Setting.Copy(old.Body, next.Body, Same);
            next.Body.Take(old.Body, false);
            next.Connected = true;
        }
    }

    static void Pair(Entity from, Entity to, Dictionary<Entity, Entity> known)
    {
        known[from] = to;
        var left = to.Children.ToList();
        foreach (var child in from.Children)
            if (left.Find(other => other.Name == child.Name) is { } copy)
            {
                left.Remove(copy);
                Pair(child, copy, known);
            }
    }

    // ----------------------------------------------------------------- the end

    readonly List<(Thing What, float Left)> doomed = [];
    readonly List<(Action Run, float Left)> planned = [];

    internal void DestroyLater(Thing thing, float seconds) => doomed.Add((thing, seconds));
    internal void Later(float seconds, Action run) => planned.Add((run, seconds));

    void RemoveDoomed()
    {
        // OnDestroy may destroy more, which happens at once then.
        for (var i = 0; i < doomed.Count; i++)
        {
            var (thing, left) = doomed[i];
            if (left > 0)
                continue;
            doomed.RemoveAt(i--);
            if (Thing.IsGone(thing))
                continue;
            switch (thing)
            {
                case GameObject whole:
                    foreach (var state in GameObject.Below(whole.Entity, true).SelectMany(Alive).ToArray())
                        End(state);
                    whole.Entity.Destroy();
                    break;
                case Mind { State: { } state }:
                    End(state);
                    byObject.GetValueOrDefault(state.Entity.Id)?.Remove(state);
                    order.Remove(state);
                    break;
                case Part part:
                    Off.Remove((part.Entity.Id, part.Key));
                    part.Entity.RemoveComponent(part.Key);
                    break;
                case UnityEngine.Transform:
                    LogError("a Transform cannot be destroyed. Write Destroy(gameObject) for the whole object");
                    break;
            }
        }
    }

    void End(State state)
    {
        if (state.Body == null || state.Removed)
            return;
        if (state.Shown)
            Tell(state, "OnDisable");
        state.Shown = false;
        if (state.Awoken)
            Tell(state, "OnDestroy");
        state.Removed = true;
        state.Body.StopAllCoroutines();
        state.Body.CancelInvoke();
    }

    /// <summary>The engine already removed these, for example with the scene.</summary>
    void Lost(IEnumerable<State> states)
    {
        foreach (var state in states.ToArray())
        {
            if (state.Body is not { } body || state.Removed || state.Failed)
                continue;
            foreach (var name in new[] { state.Shown ? "OnDisable" : "", state.Awoken ? "OnDestroy" : "" })
                try
                {
                    Messages.Call(body, name);
                }
                catch (ScriptException)
                {
                    // Its object cannot be used any more.
                }
                catch (Exception problem)
                {
                    Fail(state, problem);
                }
            state.Removed = true;
        }
    }

    // ------------------------------------------------------------- each frame

    void Before(string stage, float delta)
    {
        InFixed = stage == "fixed_update";
        if (stage == "start")
            // A script that wakes up can add others.
            for (var before = -1; before != order.Count;)
            {
                before = order.Count;
                Awaken(order.ToArray());
            }
        // Whoever destroys itself in Awake never starts, such as a second GameManager.
        if (stage == "start")
            RemoveDoomed();
        if (stage != "update")
            return;
        (RealDelta, lastTime) = (MathF.Min(RealTime - lastTime, 1 / 3f), RealTime);
        MoveAxes(Speed > 0 ? delta / Speed : RealDelta);
        if (watchesPads)
            (padsBefore, padsNow) = (padsNow, UnityEngine.Input.PadsHeld().ToHashSet());
        for (var i = 0; i < doomed.Count; i++)
            doomed[i] = (doomed[i].What, doomed[i].Left - delta);
        for (var i = 0; i < planned.Count; i++)
        {
            planned[i] = (planned[i].Run, planned[i].Left - delta);
            if (planned[i].Left > 0)
                continue;
            planned[i].Run();
            planned.RemoveAt(i--);
        }
        TellMouse();
    }

    void RunBody(State state, string stage)
    {
        if (!state.Awoken || state.Removed || !state.Shown)
            return;
        switch (stage)
        {
            case "start" when !state.Started:
                state.Started = true;
                Tell(state, "Start");
                break;
            case "update" when state.Started:
                Tell(state, "Update");
                break;
            case "fixed_update" when state.Started:
                Tell(state, "FixedUpdate");
                break;
        }
    }

    void EachBody(Action<State> run)
    {
        for (var i = 0; i < order.Count; i++)
            if (order[i] is { Body: not null, Awoken: true, Failed: false, Removed: false } state && !Rests(state))
                run(state);
    }

    void After(string stage, float delta)
    {
        if (stage == "update")
        {
            EachBody(state => Guard(state, () => state.Body.RunLater(delta)));
            EachBody(state => Guard(state, () => state.Body.RunCoroutines(Coroutine.Moment.Update)));
            EachBody(state =>
            {
                if (state.Started && state.Shown)
                    Tell(state, "LateUpdate");
            });
            EachBody(state => Guard(state, () => state.Body.RunCoroutines(Coroutine.Moment.End)));
            MoveWalkers(false, delta);
            RemoveDoomed();
            ForgetAdded();
            PlayerPrefs.Save();
            Frames++;
        }
        else if (stage == "fixed_update")
        {
            TellStay();
            EachBody(state => Guard(state, () => state.Body.RunCoroutines(Coroutine.Moment.Fixed)));
            RememberSpeeds();
            MoveWalkers(true, delta);
            RemoveDoomed();
            Steps++;
        }
        InFixed = false;
    }

    /// <summary>The engine does not know scripts that others added, so it does not say when they are gone.</summary>
    void ForgetAdded()
    {
        var gone = order.Where(state => state.Added != null && !state.Entity.Exists).ToArray();
        if (gone.Length == 0)
            return;
        Lost(gone);
        foreach (var state in gone)
            byObject.Remove(state.Entity.Id);
        order = order.Except(gone).ToList();
    }

    // --------------------------------------------------------------- the player

    HashSet<string> padsBefore = [], padsNow = [];
    bool watchesPads;

    internal bool PadReleased(string button)
    {
        if (!watchesPads)
            (watchesPads, padsNow) = (true, UnityEngine.Input.PadsHeld().ToHashSet());
        return padsBefore.Contains(button) && !padsNow.Contains(button);
    }

    /// <summary>Keys move an axis there and back in a third of a second.</summary>
    void MoveAxes(float delta)
    {
        var keys = UnityEngine.Input.FromKeys();
        float Move(float now, float wanted) => Mathf.MoveTowards(now * wanted < 0 ? 0 : now, wanted, 3 * delta);
        Axes = new UnityEngine.Vector2(Move(Axes.x, keys.x), Move(Axes.y, keys.y));
    }

    static readonly string[] mouse = ["OnMouseEnter", "OnMouseOver", "OnMouseExit", "OnMouseDown", "OnMouseDrag", "OnMouseUp", "OnMouseUpAsButton"];
    Entity under, held;

    /// <summary>OnMouseDown and its sisters, for objects with a collider.</summary>
    void TellMouse()
    {
        if (!order.Exists(state => state.Body is { } body && mouse.Any(name => Messages.Has(body.GetType(), name))))
            return;
        Entity now = null;
        if (!Ui.Hovered() && UnityEngine.Camera.main is { } camera)
        {
            var ray = Camera.Ray();
            now = Physics.RaycastAll(ray.Origin, ray.Direction, sensors: true).FirstOrDefault()?.Object;
            if (now is null && camera.orthographic)
                now = Physics.At(Camera.Mouse()).FirstOrDefault();
        }
        void Send(Entity to, string name)
        {
            if (to is not null && to.Exists)
                foreach (var state in Alive(to))
                    if (state.Awoken && !Rests(state))
                        Tell(state, name);
        }
        if (now != under)
        {
            Send(under, "OnMouseExit");
            Send(now, "OnMouseEnter");
        }
        under = now;
        Send(now, "OnMouseOver");
        if (Input.MousePressed("left"))
            Send(held = now, "OnMouseDown");
        else if (held is not null && Input.Mouse("left"))
            Send(held, "OnMouseDrag");
        else if (held is not null)
        {
            Send(held, "OnMouseUp");
            if (held == now)
                Send(held, "OnMouseUpAsButton");
            held = null;
        }
    }

    // ----------------------------------------------------- characters that walk

    sealed class Walker
    {
        public Vector Way;
        public bool Moved, InFixed;
    }
    readonly Dictionary<Entity, Walker> walkers = [];

    internal void Walk(Entity entity, Vector way)
    {
        if (!walkers.TryGetValue(entity, out var walker))
        {
            walkers[entity] = walker = new Walker();
            // Scripts from Unity add gravity to the way themselves.
            entity.SetComponent("RigidBody", new { gravity_scale = 0f });
        }
        walker.Way += way;
        (walker.Moved, walker.InFixed) = (true, InFixed);
    }

    void MoveWalkers(bool inFixed, float delta)
    {
        if (delta <= 0)
            return;
        foreach (var (entity, walker) in walkers.ToArray())
        {
            if (!entity.Exists)
            {
                walkers.Remove(entity);
                continue;
            }
            if (walker.InFixed != inFixed)
                continue;
            entity.Velocity = walker.Moved ? walker.Way / delta : Vector.Zero;
            if (!walker.Moved)
                walkers.Remove(entity);
            (walker.Way, walker.Moved) = (Vector.Zero, false);
        }
    }

    // ----------------------------------------------------- things that touch

    sealed class Touching
    {
        public Entity Own, Other, Part;
        public bool Trigger;
        /// <summary>How many of their colliders touch.</summary>
        public int Count;
    }
    readonly Dictionary<(ulong, ulong, bool), Touching> touching = [];
    readonly Dictionary<ulong, Vector> speeds = [];

    internal bool IsTouching(Entity a, Entity b) => touching.Values.Any(pair => pair.Own == a && pair.Other == b || pair.Own == b && pair.Other == a);

    static readonly string[] collisions = ["OnCollisionEnter", "OnCollisionEnter2D"];
    /// <summary>Things have lost their speed when a script hears of a collision.</summary>
    void RememberSpeeds()
    {
        speeds.Clear();
        EachBody(state =>
        {
            if (collisions.Any(name => Messages.Has(state.Body.GetType(), name)))
                speeds[state.Entity.Id] = state.Entity.Velocity;
        });
    }
    Vector SpeedOf(Entity entity) => speeds.TryGetValue(entity.Id, out var speed) ? speed : entity.Exists ? entity.Velocity : Vector.Zero;

    void Touch(Entity own, Entity other, bool trigger, Entity part, bool begins)
    {
        var key = (own.Id, other.Id, trigger);
        if (!touching.TryGetValue(key, out var pair))
        {
            if (!begins)
                return;
            touching[key] = pair = new Touching { Own = own, Other = other, Part = part, Trigger = trigger };
        }
        pair.Count += begins ? 1 : -1;
        if (begins && pair.Count == 1)
            Tell(pair, "Enter");
        if (pair.Count > 0)
            return;
        touching.Remove(key);
        // What was destroyed leaves without a message, as in Unity.
        if (other.Exists)
            Tell(pair, "Exit");
    }

    void Tell(Touching pair, string moment)
    {
        if (!byObject.TryGetValue(pair.Own.Id, out var states))
            return;
        var kind = (pair.Trigger ? "OnTrigger" : "OnCollision") + moment;
        foreach (var state in states.ToArray())
        {
            if (state.Body is not { } body || !state.Awoken || state.Removed)
                continue;
            var (has, hasFlat) = (Messages.Has(body.GetType(), kind), Messages.Has(body.GetType(), kind + "2D"));
            if (!has && !hasFlat)
                continue;
            var flat = Parts.IsFlat(pair.Own);
            if (!(flat ? hasFlat : has))
            {
                Hint($"{state.File} has {kind}{(flat ? "" : "2D")}, but `{pair.Own.Name}` belongs to {(flat ? "2D" : "3D")} physics. Write {kind}{(flat ? "2D" : "")}, or change the Dimension of the object");
                continue;
            }
            object given;
            var speed = (SpeedOf(pair.Other) - SpeedOf(pair.Own)).ToUnity();
            if (pair.Trigger)
                given = AnyCollider.Of(pair.Part);
            else if (flat)
                given = new Collision2D { Other = pair.Other, relativeVelocity = speed };
            else
                given = new Collision { Other = pair.Other, relativeVelocity = speed };
            Tell(state, flat ? kind + "2D" : kind, given);
        }
    }

    void TellStay()
    {
        foreach (var (key, pair) in touching.ToArray())
            if (!pair.Own.Exists || !pair.Other.Exists)
                touching.Remove(key);
            else if (!resting.Contains(pair.Own.Id))
                Tell(pair, "Stay");
    }

    // ---------------------------------------------------------- the interface

    readonly Dictionary<(ulong, string), UnityEventBase> events = [];

    internal T EventOf<T>(Entity entity, string name) where T : UnityEventBase, new()
    {
        if (events.TryGetValue((entity.Id, name), out var found) && found is T known)
            return known;
        var made = new T();
        events[(entity.Id, name)] = made;
        return made;
    }

    /// <summary>Everything the engine tells an object, before its scripts are called by name.</summary>
    void Hear(Entity target, string name, List<Data> values)
    {
        if (name is "on_touch" or "on_leave")
        {
            // The engine's own scripts only look at the first value.
            var trigger = values.Count > 1 && values[1].Kind == Data.Kinds.Bool && values[1].Bool;
            var part = values.Count > 2 ? values[2].Entity : values[0].Entity;
            if (hasBodies && byObject.ContainsKey(target.Id))
                Touch(target, values[0].Entity, trigger, part, name == "on_touch");
            return;
        }
        if (name == "on_click" && hasBodies && byObject.TryGetValue(target.Id, out var states))
            foreach (var state in states.ToArray())
                if (state.Body is IPointerClickHandler handler && state.Awoken && !Rests(state))
                    Guard(state, () => handler.OnPointerClick(new PointerEventData { pointerPress = new GameObject(values[0].Entity) }));
        if (values.Count == 0 || values[0].Kind != Data.Kinds.Entity || values[0].Entity != target || !events.TryGetValue((target.Id, name), out var heard))
            return;
        try
        {
            switch (heard)
            {
                case UnityEvent click: click.Invoke(); break;
                case UnityEvent<bool> toggled: toggled.Invoke(values[1].Bool); break;
                case UnityEvent<float> moved:
                    moved.Invoke(new GameObject(target).GetComponent<UnityEngine.UI.Slider>()?.value ?? values[1].Number);
                    break;
                case UnityEvent<int> chosen: chosen.Invoke((int)values[1].Number); break;
                case UnityEvent<string> typed: typed.Invoke(values[1].Text); break;
            }
        }
        catch (Exception problem)
        {
            LogError(Describe(problem));
        }
    }

    /// <summary>A function with the name of an engine's event, unless it hears of it already.</summary>
    bool Listens(State state, Entity target, string name) =>
        state.Body is { } body && events.TryGetValue((target.Id, name), out var heard) && heard.Has(body, method => Plain(method) == Plain(name));

    // ------------------------------------------------- a new version of scripts

    /// <summary>Functions that Unity calls and this engine does not.</summary>
    static readonly Dictionary<string, string> never = new()
    {
        ["OnGUI"] = "Make elements such as UiText and UiButton in the editor instead",
        ["OnControllerColliderHit"] = "Use OnCollisionEnter on the other object, or Physics.OverlapSphere",
        ["OnBecameVisible"] = "Compare the place with Camera.main.WorldToViewportPoint in Update",
        ["OnBecameInvisible"] = "Compare the place with Camera.main.WorldToViewportPoint in Update",
        ["OnApplicationQuit"] = "PlayerPrefs are saved by themselves",
        ["OnApplicationPause"] = "The engine does not tell scripts about it",
        ["OnApplicationFocus"] = "The engine does not tell scripts about it",
        ["OnParticleCollision"] = "Particles touch nothing",
        ["OnJointBreak"] = "There are no joints",
        ["OnAnimatorMove"] = "Move the object in Update",
        ["OnAnimatorIK"] = "There is no inverse kinematics",
        ["OnRenderImage"] = "The look of the picture is set in the scene",
    };

    void LookForUnknown(IEnumerable<Type> known)
    {
        foreach (var type in known)
            if (type.IsSubclassOf(typeof(Mind)))
                foreach (var (name, help) in never)
                    if (Messages.Has(type, name))
                        Hint($"{type.Name}.{name} is never called in this engine. {help}");
    }

    /// <summary>After the values were moved: what Unity's own base class keeps, and what buttons call.</summary>
    static void MoveBody(Mind old, Mind next)
    {
        next.Take(old);
        old.State = null;
    }

    void MoveEvents(Move move)
    {
        foreach (var heard in events.Values)
            heard.Renew(move);
    }

    /// <summary>Fields of the inspector that are empty, for a message about null.</summary>
    static string Empty(State state)
    {
        if (state.Body is not { } body)
            return "";
        var empty = Setting.Of(body.GetType()).Where(one => one.IsReference && one.Get(body) is null or Thing && Thing.IsGone(one.Get(body) as Thing))
            .Select(one => $"`{one.Name}`").ToArray();
        return empty.Length == 0 ? "" : $". These fields are empty: {string.Join(", ", empty)}. Write the name of an object or prefab into them in the inspector";
    }
}
