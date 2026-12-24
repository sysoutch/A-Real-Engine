using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine;

/// <summary>
/// The base of everything that scripts from Unity hold on to. Something that is
/// gone from the game counts as null: <c>if (target == null)</c>.
/// </summary>
public class Object
{
    /// <summary>Whether it is still there.</summary>
    internal virtual bool Alive => true;
    /// <summary>What two variables have in common that mean the same thing.</summary>
    internal virtual object Identity => this;

    public virtual string name { get; set; } = "";
    public HideFlags hideFlags { get; set; }

    public int GetInstanceID() => GetHashCode();
    public override string ToString() => $"{name} ({GetType().Name})";

    public static bool operator ==(Object a, Object b)
    {
        var (gone, alsoGone) = (IsGone(a), IsGone(b));
        return gone || alsoGone ? gone && alsoGone : a.Identity.Equals(b.Identity);
    }
    public static bool operator !=(Object a, Object b) => !(a == b);
    public static implicit operator bool(Object a) => !IsGone(a);
    internal static bool IsGone(Object a) => a is null || !a.Alive;

    public override bool Equals(object other) =>
        other is Object thing && (ReferenceEquals(this, thing) || !ReferenceEquals(Identity, this) && Identity.Equals(thing.Identity));
    public override int GetHashCode() =>
        ReferenceEquals(Identity, this) ? System.Runtime.CompilerServices.RuntimeHelpers.GetHashCode(this) : Identity.GetHashCode();

    // --------------------------------------------------------------- the end

    /// <summary>At the end of this frame, or after some seconds.</summary>
    public static void Destroy(Object thing, float seconds = 0)
    {
        if (!IsGone(thing))
            Host.Now.DestroyLater(thing, seconds);
    }

    [Obsolete("Use Destroy, which removes it at the end of the frame.", true)]
    public static void DestroyImmediate(Object thing, bool allowDestroyingAssets = false) { }

    /// <summary>Keeps the object when another scene is loaded.</summary>
    public static void DontDestroyOnLoad(Object thing) => GameObject.Of(thing).transform.root.Entity.Keep();

    // ---------------------------------------------------------------- copies

    /// <summary>Adds an object from a prefab, or one like another in the scene, and gives the same part of it that was passed.</summary>
    public static T Instantiate<T>(T original) where T : Object => Copy(original, null, null, null, true);
    public static T Instantiate<T>(T original, Vector3 position, Quaternion rotation) where T : Object =>
        Copy(original, position, rotation, null, true);
    public static T Instantiate<T>(T original, Vector3 position, Quaternion rotation, Transform parent) where T : Object =>
        Copy(original, position, rotation, parent, true);
    public static T Instantiate<T>(T original, Transform parent) where T : Object => Copy(original, null, null, parent, false);
    public static T Instantiate<T>(T original, Transform parent, bool worldPositionStays) where T : Object =>
        Copy(original, null, null, parent, worldPositionStays);

    static T Copy<T>(T original, Vector3? position, Quaternion? rotation, Transform parent, bool inWorld) where T : Object
    {
        if (IsGone(original))
            throw new ScriptException("there is nothing to copy. Write the name of a prefab into the field in the inspector");
        if (original is ScriptableObject)
            return (T)original.MemberwiseClone();
        var from = GameObject.Of(original);
        var (at, turned) = (position?.ToEngine(), rotation?.AnglesToEngine());
        var made = new GameObject(from.Prefab != null ? Engine.Spawn(from.Prefab, at, turned) : from.Entity.Copy(at, turned));
        if (from.Prefab == null)
            Host.Now.CopyValues(from.Entity, made.Entity);
        if (!IsGone(parent))
            made.transform.SetParent(parent, inWorld);
        Host.Now.Awaken(made.Entity);
        return original is GameObject ? (T)(Object)made : (T)made.Part(original.GetType())
            ?? throw new ScriptException($"`{made.name}` has no {original.GetType().Name}");
    }

    // --------------------------------------------------------------- finding

    public static T FindObjectOfType<T>(bool includeInactive = false) where T : class => All(typeof(T)).FirstOrDefault() as T;
    public static T FindAnyObjectByType<T>() where T : class => FindObjectOfType<T>();
    public static T FindFirstObjectByType<T>() where T : class => FindObjectOfType<T>();
    public static T[] FindObjectsOfType<T>(bool includeInactive = false) where T : class => All(typeof(T)).Cast<T>().ToArray();
    public static T[] FindObjectsByType<T>(FindObjectsSortMode sortMode = FindObjectsSortMode.None) where T : class => FindObjectsOfType<T>();
    public static Object FindObjectOfType(Type type) => All(type).FirstOrDefault() as Object;
    public static Object[] FindObjectsOfType(Type type) => All(type).OfType<Object>().ToArray();

    static IEnumerable<object> All(Type type)
    {
        if (type == typeof(GameObject))
            return Engine.FindWith("Transform").Select(entity => new GameObject(entity));
        return Host.Now.Bodies(type).Concat(Parts.Everywhere(type));
    }
}

[Flags]
public enum HideFlags { None = 0, HideInHierarchy = 1, HideInInspector = 2, DontSave = 52, HideAndDontSave = 61 }
public enum FindObjectsSortMode { None, InstanceID }
public enum SendMessageOptions { RequireReceiver, DontRequireReceiver }
public enum PrimitiveType { Sphere, Capsule, Cylinder, Cube, Plane, Quad }
public enum Space { World, Self }

/// <summary>An object of the scene, or a prefab that <see cref="Object.Instantiate{T}(T)"/> can copy.</summary>
public sealed class GameObject : Object
{
    readonly Entity entity;
    /// <summary>The name of the prefab, if it is not an object of the scene.</summary>
    internal readonly string Prefab;

    internal GameObject(Entity entity) => this.entity = entity;
    internal GameObject(string prefab, bool isPrefab) => Prefab = prefab;

    public GameObject() : this("New Game Object") { }
    public GameObject(string name, params Type[] components)
    {
        entity = Engine.Spawn(new { name });
        foreach (var type in components)
            AddComponent(type);
    }

    /// <summary>The same object for the engine's own functions, such as <c>gameObject.Entity.Play("run")</c>.</summary>
    public Entity Entity => entity
        ?? throw new ScriptException($"`{Prefab}` is a prefab. Copy it with Instantiate, and use what that returns");

    internal static GameObject Of(Object thing) => thing switch
    {
        GameObject self => self,
        Component part => part.gameObject,
        _ => throw new ScriptException($"{thing} is not an object of the scene"),
    };

    internal static bool IsPrefab(string name) =>
        !string.IsNullOrEmpty(name) && Host.IsPrefab(name);

    internal override bool Alive => entity is null || entity.Exists;
    internal override object Identity => (object)entity ?? Prefab;

    public override string name
    {
        get => entity is null ? PrefabLabel : entity.Name;
        set => Entity.Name = value;
    }
    string PrefabLabel => System.IO.Path.GetFileName(Prefab).Split('.')[0];

    public GameObject gameObject => this;
    public Transform transform => new(this);

    /// <summary>
    /// The engine has no tags. Until a script sets another one, it is the name
    /// without a number at its end: "Enemy 3" and "Enemy (3)" are tagged "Enemy".
    /// </summary>
    public string tag
    {
        get => entity is not null && Host.Now.Tags.TryGetValue(entity.Id, out var own) ? own : TagOf(name);
        set => Host.Now.Tags[Entity.Id] = value;
    }
    public bool CompareTag(string other) => tag == other || name == other;

    static string TagOf(string name)
    {
        var end = name.Length;
        if (name.EndsWith(')') && name.LastIndexOf('(') is > 0 and var open && name[(open + 1)..^1].All(char.IsDigit))
            end = open;
        else
            while (end > 0 && char.IsDigit(name[end - 1]))
                end--;
        var bare = name[..end].TrimEnd();
        return bare.Length == 0 ? name : bare;
    }

    /// <summary>The first layer that its Collider is a member of, counted from 0.</summary>
    public int layer
    {
        get => System.Numerics.BitOperations.TrailingZeroCount(LayerMask.Of(Entity)) & 31;
        set => Entity.SetComponent("Collider", new { layers = new { memberships = 1u << value } });
    }

    public bool activeSelf => Entity.Active;
    public bool activeInHierarchy
    {
        get
        {
            for (var one = Entity; one is not null; one = one.Parent)
                if (!one.Active)
                    return false;
            return true;
        }
    }
    [Obsolete("Use SetActive, activeSelf or activeInHierarchy.", true)]
    public bool active { get; set; }
    [Obsolete("Every object can move here, so leave this out.", true)]
    public bool isStatic { get; set; }
    [Obsolete("Use SceneManager.GetActiveScene().", true)]
    public SceneManagement.Scene scene => default;

    /// <summary>Whether it is seen, heard and touched, and its scripts run, with everything inside.</summary>
    public void SetActive(bool value)
    {
        Entity.Active = value;
        Host.Now.LookWhoRests();
        if (activeInHierarchy)
            Host.Now.Awaken(Entity);
    }

    // ------------------------------------------------------------------ parts

    public T GetComponent<T>() => Part(typeof(T)) is T part ? part : default;
    public Component GetComponent(Type type) => Part(type) as Component;
    public Component GetComponent(string type) => All(typeof(Component)).OfType<Component>().FirstOrDefault(part => part.GetType().Name == type);
    public bool TryGetComponent<T>(out T component)
    {
        var found = Part(typeof(T));
        component = found is T part ? part : default;
        return found is T;
    }
    public bool TryGetComponent(Type type, out Component component) => (component = GetComponent(type)) is not null;
    public T[] GetComponents<T>() => All(typeof(T)).Cast<T>().ToArray();
    public Component[] GetComponents(Type type) => All(type).OfType<Component>().ToArray();

    public T GetComponentInChildren<T>(bool includeInactive = false) => GetComponentsInChildren<T>(includeInactive).FirstOrDefault();
    public T[] GetComponentsInChildren<T>(bool includeInactive = false) =>
        Below(Entity, includeInactive).SelectMany(one => new GameObject(one).All(typeof(T))).Cast<T>().ToArray();
    public T GetComponentInParent<T>(bool includeInactive = false) => GetComponentsInParent<T>(includeInactive).FirstOrDefault();
    public T[] GetComponentsInParent<T>(bool includeInactive = false) =>
        Above(Entity).SelectMany(one => new GameObject(one).All(typeof(T))).Cast<T>().ToArray();

    static IEnumerable<Entity> Above(Entity entity)
    {
        for (var one = entity; one is not null; one = one.Parent)
            yield return one;
    }

    /// <summary>The object itself and everything inside.</summary>
    internal static IEnumerable<Entity> Below(Entity entity, bool alsoInactive)
    {
        yield return entity;
        foreach (var child in entity.Children)
            if (alsoInactive || child.Active)
                foreach (var one in Below(child, alsoInactive))
                    yield return one;
    }

    internal object Part(Type type)
    {
        if (type == typeof(Transform))
            return transform;
        // Of a prefab nothing exists yet, but it can be passed on to Instantiate.
        if (Prefab != null)
            return Parts.OfPrefab(this, type);
        return All(type).FirstOrDefault();
    }

    IEnumerable<object> All(Type type)
    {
        if (Prefab != null)
            return Part(type) is { } one ? [one] : [];
        IEnumerable<object> parts = Host.Now.Bodies(Entity, type);
        if (type.IsAssignableFrom(typeof(Transform)))
            parts = parts.Prepend(transform);
        return parts.Concat(Parts.On(this, type));
    }

    public T AddComponent<T>() where T : Component => (T)AddComponent(typeof(T));
    public Component AddComponent(Type type) =>
        type.IsSubclassOf(typeof(MonoBehaviour)) ? Host.Now.AddBody(Entity, type) : Parts.Add(this, type);

    // --------------------------------------------------------------- messages

    /// <summary>Calls a function in all scripts of the object that have it.</summary>
    public void SendMessage(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver) =>
        Entity.Send(methodName, value == null ? [] : [value]);
    public void SendMessage(string methodName, SendMessageOptions options) => SendMessage(methodName);
    public void BroadcastMessage(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver)
    {
        foreach (var one in Below(Entity, false).ToArray())
            new GameObject(one).SendMessage(methodName, value);
    }
    public void SendMessageUpwards(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver)
    {
        foreach (var one in Above(Entity).ToArray())
            new GameObject(one).SendMessage(methodName, value);
    }

    // ---------------------------------------------------------------- finding

    /// <summary>"Player", or "Player/Hand" for an object inside of another.</summary>
    public static GameObject Find(string name)
    {
        var parts = name.Trim('/').Split('/', 2);
        foreach (var entity in Engine.FindAll(parts[0]))
        {
            var found = new GameObject(entity);
            if (parts.Length == 1)
                return found;
            if (found.transform.Find(parts[1]) is { } inside)
                return inside.gameObject;
        }
        return null;
    }

    public static GameObject FindWithTag(string tag) => Tagged(tag).FirstOrDefault();
    public static GameObject FindGameObjectWithTag(string tag) => FindWithTag(tag);
    public static GameObject[] FindGameObjectsWithTag(string tag) => Tagged(tag).ToArray();

    static IEnumerable<GameObject> Tagged(string tag) =>
        Engine.FindWith("Transform").Select(entity => new GameObject(entity)).Where(one => one.CompareTag(tag));

    /// <summary>A simple shape that things bump into.</summary>
    public static GameObject CreatePrimitive(PrimitiveType type)
    {
        var mesh = type == PrimitiveType.Quad ? "plane" : type.ToString().ToLowerInvariant();
        object shape = type switch
        {
            PrimitiveType.Sphere => new { type = "Sphere", radius = 0.5f },
            PrimitiveType.Capsule => new { type = "Capsule", radius = 0.5f, height = 2f },
            PrimitiveType.Plane or PrimitiveType.Quad => new { type = "Box", size = new Vector(1, 0.01f, 1) },
            _ => new { type = "Box", size = Vector.One },
        };
        var entity = Engine.Spawn(new { name = type.ToString(), MeshRenderer = new { mesh }, Collider = new { shape } });
        // A plane is ten meters wide in Unity, and a cylinder two meters high.
        entity.Scale = type switch
        {
            PrimitiveType.Plane => new Vector(10, 1, 10),
            PrimitiveType.Cylinder => new Vector(1, 2, 1),
            _ => Vector.One,
        };
        return new GameObject(entity);
    }
}

/// <summary>A part of an object.</summary>
public class Component : Object
{
    internal GameObject Owner;

    public GameObject gameObject => Owner
        ?? throw new ScriptException("this belongs to no object yet. Use it in Awake or Start, not in a constructor or for the first value of a field");
    public Transform transform => gameObject.transform;
    /// <summary>The same object for the engine's own functions, such as <c>Entity.Play("run")</c>.</summary>
    public Entity Entity => gameObject.Entity;
    public string tag { get => gameObject.tag; set => gameObject.tag = value; }
    public override string name { get => gameObject.name; set => gameObject.name = value; }

    internal override bool Alive => Owner is null || Owner.Alive;
    internal override object Identity => Owner is null ? this : (Owner.Identity, GetType());

    public bool CompareTag(string tag) => gameObject.CompareTag(tag);
    public T GetComponent<T>() => gameObject.GetComponent<T>();
    public Component GetComponent(Type type) => gameObject.GetComponent(type);
    public Component GetComponent(string type) => gameObject.GetComponent(type);
    public bool TryGetComponent<T>(out T component) => gameObject.TryGetComponent(out component);
    public bool TryGetComponent(Type type, out Component component) => gameObject.TryGetComponent(type, out component);
    public T[] GetComponents<T>() => gameObject.GetComponents<T>();
    public T GetComponentInChildren<T>(bool includeInactive = false) => gameObject.GetComponentInChildren<T>(includeInactive);
    public T[] GetComponentsInChildren<T>(bool includeInactive = false) => gameObject.GetComponentsInChildren<T>(includeInactive);
    public T GetComponentInParent<T>(bool includeInactive = false) => gameObject.GetComponentInParent<T>(includeInactive);
    public T[] GetComponentsInParent<T>(bool includeInactive = false) => gameObject.GetComponentsInParent<T>(includeInactive);
    public void SendMessage(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver) =>
        gameObject.SendMessage(methodName, value, options);
    public void SendMessage(string methodName, SendMessageOptions options) => gameObject.SendMessage(methodName, options);
    public void BroadcastMessage(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver) =>
        gameObject.BroadcastMessage(methodName, value, options);
    public void SendMessageUpwards(string methodName, object value = null, SendMessageOptions options = SendMessageOptions.RequireReceiver) =>
        gameObject.SendMessageUpwards(methodName, value, options);
}

/// <summary>A part that can be switched off.</summary>
public abstract class Behaviour : Component
{
    public abstract bool enabled { get; set; }
    public bool isActiveAndEnabled => enabled && gameObject.activeInHierarchy;
}

/// <summary>Values that scripts share. Make one with <see cref="CreateInstance{T}"/>.</summary>
public class ScriptableObject : Object
{
    public static T CreateInstance<T>() where T : ScriptableObject => (T)CreateInstance(typeof(T));
    public static ScriptableObject CreateInstance(Type type)
    {
        var made = (ScriptableObject)Host.Make(type);
        Messages.Call(made, "Awake");
        Messages.Call(made, "OnEnable");
        return made;
    }
}
