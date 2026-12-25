// Which components of the engine stand behind the types of Unity.
using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine;

/// <summary>A part of an object that the engine has a component for.</summary>
public abstract class Part : Behaviour
{
    /// <summary>The engine's component.</summary>
    internal string Key;

    internal override object Identity => Owner is null ? this : (Owner.Identity, Key);
    internal override bool Alive => base.Alive && (Owner?.Prefab != null || Parts.Has(Entity, Key));

    /// <summary>All values of the component, also while it is switched off.</summary>
    internal Data Values => Host.Now.Off.TryGetValue((Entity.Id, Key), out var kept) ? kept : Entity.GetComponent(Key);
    internal void Change(object changes)
    {
        // Something that is switched off gets its changes when it is back.
        if (Host.Now.Off.TryGetValue((Entity.Id, Key), out var kept))
            Join(kept.Map, Data.Of(changes));
        else
            Entity.SetComponent(Key, changes);
    }

    /// <summary>Changes only the values that are named, also further inside.</summary>
    internal static Dictionary<string, Data> Join(Dictionary<string, Data> values, Data changes)
    {
        foreach (var (name, value) in changes.Map)
            values[name] = value.Kind != Data.Kinds.Map ? value
                : Join(values.TryGetValue(name, out var old) && old.Kind == Data.Kinds.Map ? old.Map : [], value);
        return values;
    }

    /// <summary>Takes the component away and keeps its values.</summary>
    public override bool enabled
    {
        get => !Host.Now.Off.ContainsKey((Entity.Id, Key));
        set
        {
            if (value == enabled)
                return;
            var place = (Entity.Id, Key);
            if (value)
            {
                Host.Now.Off.Remove(place, out var kept);
                Entity.SetComponent(Key, kept);
            }
            else
            {
                Host.Now.Off[place] = Entity.GetComponent(Key);
                Entity.RemoveComponent(Key);
            }
        }
    }
}

static class Parts
{
    /// <param name="Fits">Whether an object that has the component also has this type, by the component's values.</param>
    /// <param name="Usual">What a new one starts with.</param>
    sealed record Kind(Type Type, string Key, Func<Part> Make, Func<Entity, Data, bool> Fits = null, Func<Entity, object> Usual = null);

    static readonly Kind[] all =
    [
        new(typeof(Rigidbody), "RigidBody", () => new Rigidbody(), (entity, _) => !IsFlat(entity)),
        new(typeof(Rigidbody2D), "RigidBody", () => new Rigidbody2D(), (entity, _) => IsFlat(entity)),
        new(typeof(CharacterController), "CharacterController", () => new CharacterController()),
        Shape<BoxCollider>("Box", false, _ => new { size = Vector.One }),
        Shape<SphereCollider>("Sphere", false, _ => new { radius = 0.5f }),
        Shape<CapsuleCollider>("Capsule", false, _ => new { radius = 0.5f, height = 2f }),
        new(typeof(MeshCollider), "MeshCollider", () => new MeshCollider()),
        Shape<BoxCollider2D>("Box", true, _ => new { size = Vector.One }),
        Shape<CircleCollider2D>("Sphere", true, _ => new { radius = 0.5f }),
        Shape<CapsuleCollider2D>("Capsule", true, _ => new { radius = 0.5f, height = 2f }),
        Shape<PolygonCollider2D>("Convex", true, null),
        // Unity's agents stop right at their goal.
        new(typeof(AI.NavMeshAgent), "NavAgent", () => new AI.NavMeshAgent(), null, _ => new { stop_distance = 0f }),
        new(typeof(AI.NavMeshObstacle), "NavObstacle", () => new AI.NavMeshObstacle(), null, entity => new { blocks = "Avoid", size = Has(entity, "Collider") ? Vector.Zero : Vector.One }),
        new(typeof(Camera), "Camera", () => new Camera()),
        new(typeof(Light), "PointLight", () => new Light()),
        new(typeof(Light), "DirectionalLight", () => new Light()),
        new(typeof(Light), "Light2d", () => new Light()),
        new(typeof(MeshRenderer), "MeshRenderer", () => new MeshRenderer()),
        new(typeof(SpriteRenderer), "Sprite", () => new SpriteRenderer()),
        new(typeof(AudioSource), "AudioSource", () => new AudioSource()),
        new(typeof(AudioListener), "AudioListener", () => new AudioListener()),
        new(typeof(ParticleSystem), "ParticleEmitter", () => new ParticleSystem()),
        new(typeof(Animator), "AnimationStates", () => new Animator()),
        new(typeof(Animator), "AnimationPlayer", () => new Animator()),
        new(typeof(Animator), "SpriteAnimation", () => new Animator()),
        new(typeof(Animation), "AnimationPlayer", () => new Animation()),
        new(typeof(Animation), "SpriteAnimation", () => new Animation()),
        new(typeof(TextMesh), "Text2d", () => new TextMesh()),
        new(typeof(TMPro.TextMeshPro), "Text2d", () => new TMPro.TextMeshPro()),
        new(typeof(TMPro.TextMeshProUGUI), "UiText", () => new TMPro.TextMeshProUGUI()),
        new(typeof(UI.Text), "UiText", () => new UI.Text()),
        new(typeof(UI.Button), "UiButton", () => new UI.Button()),
        new(typeof(UI.Toggle), "UiToggle", () => new UI.Toggle()),
        new(typeof(UI.Slider), "UiBar", () => new UI.Slider(), null, _ => new { slider = true }),
        new(typeof(UI.Image), "UiPanel", () => new UI.Image()),
        // The full part of a bar is an image of its own in Unity.
        new(typeof(UI.Image), "UiBar", () => new UI.Image(), (entity, _) => !Has(entity, "UiPanel")),
        new(typeof(TMPro.TMP_Dropdown), "UiChoice", () => new TMPro.TMP_Dropdown()),
        new(typeof(UI.Dropdown), "UiChoice", () => new UI.Dropdown()),
        new(typeof(TMPro.TMP_InputField), "UiField", () => new TMPro.TMP_InputField()),
        new(typeof(UI.InputField), "UiField", () => new UI.InputField()),
        new(typeof(CanvasGroup), "UiElement", () => new CanvasGroup()),
        new(typeof(Canvas), "UiElement", () => new Canvas()),
    ];

    static Kind Shape<T>(string shape, bool flat, Func<Entity, object> size) where T : Part, new() => new(
        typeof(T), "Collider", () => new T(),
        (entity, values) => IsFlat(entity) == flat && (values["shape"].Kind == Data.Kinds.Map ? values["shape"]["type"].Text : "") == shape,
        size == null ? null : entity => new { shape = Merge(shape, size(entity)) });

    static Data Merge(string shape, object size)
    {
        var map = Data.Of(size).Map;
        map["type"] = shape;
        return map;
    }

    /// <summary>Whether it takes part in 2D physics. A collider goes with the body above it.</summary>
    internal static bool IsFlat(Entity entity)
    {
        var own = entity;
        for (var one = entity; one is not null; one = one.Parent)
            if (Has(one, "RigidBody"))
            {
                own = one;
                break;
            }
        return own.GetComponent("Dimension") is { Kind: Data.Kinds.Text } dimension && dimension.Text == "D2";
    }

    internal static bool Has(Entity entity, string key) =>
        Host.Now.Off.ContainsKey((entity.Id, key)) || !entity.GetComponent(key).IsNil;

    static Data Values(Entity entity, string key) =>
        Host.Now.Off.TryGetValue((entity.Id, key), out var kept) ? kept : Host.TryCall(Host.Kinds.Method, "get", out var values, entity, key) ? values : default;

    /// <summary>Everything of this type that the object has. With "Component", one for each component.</summary>
    internal static IEnumerable<Part> On(GameObject owner, Type type)
    {
        foreach (var kind in Fitting(type))
        {
            var values = Values(owner.Entity, kind.Key);
            if (!values.IsNil && kind.Fits?.Invoke(owner.Entity, values) != false)
                yield return Make(kind, owner);
        }
    }

    static readonly Dictionary<Type, Kind[]> fitting = [];

    static Kind[] Fitting(Type type)
    {
        lock (fitting)
        {
            if (fitting.TryGetValue(type, out var found))
                return found;
            found = all.Where(kind => type.IsAssignableFrom(kind.Type)).ToArray();
            // Types of games are left out, so that their old versions can go.
            if (type.Assembly == typeof(Parts).Assembly)
                fitting[type] = found;
            return found;
        }
    }

    static Part Make(Kind kind, GameObject owner)
    {
        var part = kind.Make();
        (part.Owner, part.Key) = (owner, kind.Key);
        return part;
    }

    internal static IEnumerable<Part> Everywhere(Type type) => Fitting(type).Select(kind => kind.Key).Distinct()
        .SelectMany(key => Host.TryCall(Host.Kinds.Function, "find_with", out var found, key) ? Engine.Entities(found) : [])
        .Distinct().SelectMany(entity => On(new GameObject(entity), type));

    /// <summary>What a prefab may have. It is only passed on, since nothing is there to look at yet.</summary>
    internal static Component OfPrefab(GameObject prefab, Type type)
    {
        if (type.IsSubclassOf(typeof(MonoBehaviour)) && !type.IsAbstract)
        {
            var body = Host.New(type) as MonoBehaviour;
            body.Owner = prefab;
            return body;
        }
        return Fitting(type).FirstOrDefault() is { } kind ? Make(kind, prefab) : null;
    }

    internal static Component Add(GameObject owner, Type type)
    {
        var known = Fitting(type);
        if (known.Length == 0)
            throw new ScriptException($"a {type.Name} cannot be added");
        if (On(owner, type).FirstOrDefault() is { } there)
            return there;
        var kind = known[0];
        var entity = owner.Entity;
        if (type.Name.EndsWith("2D"))
            entity.SetComponent("Dimension", "D2");
        if (type == typeof(CharacterController) && !Has(entity, "Collider"))
            entity.SetComponent("Collider", new { shape = new { type = "Capsule", radius = 0.5f, height = 2f } });
        if (type == typeof(AudioSource))
            // It has nothing to play yet, and waits for its clip.
            Host.Now.Off[(entity.Id, kind.Key)] = new Dictionary<string, Data>
            {
                ["volume"] = 1, ["pitch"] = 1, ["pan"] = 0, ["looping"] = false, ["paused"] = true,
            };
        else
            entity.SetComponent(kind.Key, kind.Usual?.Invoke(entity));
        return Make(kind, owner);
    }
}
