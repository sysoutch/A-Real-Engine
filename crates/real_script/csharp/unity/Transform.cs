using System;
using System.Collections;
using RealEngine;

namespace UnityEngine;

/// <summary>Where an object is. Places have Unity's directions: forward is +Z.</summary>
public class Transform : Component, IEnumerable
{
    internal Transform(GameObject owner) => Owner = owner;

    /// <summary>A prefab lies at zero, for <c>prefab.transform.rotation</c>.</summary>
    bool IsPrefab => gameObject.Prefab != null;

    // ----------------------------------------------------------------- place

    public Vector3 position
    {
        get => IsPrefab ? Vector3.zero : Entity.WorldPosition.ToUnity();
        set => Entity.WorldPosition = value.ToEngine();
    }

    public Vector3 localPosition
    {
        get => IsPrefab ? Vector3.zero : Entity.Position.ToUnity();
        set => Entity.Position = value.ToEngine();
    }

    public Quaternion localRotation
    {
        get => IsPrefab ? Quaternion.identity : LocalRotation(Entity);
        set => Entity.Rotation = value.AnglesToEngine();
    }

    public Quaternion rotation
    {
        get => IsPrefab ? Quaternion.identity : Rotation(Entity);
        set => localRotation = Entity.Parent is { } above ? Quaternion.Inverse(Rotation(above)) * value : value;
    }

    static Quaternion LocalRotation(Entity entity) => Quaternion.Euler(entity.Rotation.AnglesToUnity());

    static Quaternion Rotation(Entity entity)
    {
        var turn = LocalRotation(entity);
        for (var above = entity.Parent; above is not null; above = above.Parent)
            turn = LocalRotation(above) * turn;
        return turn;
    }

    public Vector3 eulerAngles { get => rotation.eulerAngles; set => rotation = Quaternion.Euler(value); }
    public Vector3 localEulerAngles { get => localRotation.eulerAngles; set => localRotation = Quaternion.Euler(value); }

    // A size has no direction, so it is not mirrored.
    public Vector3 localScale
    {
        get => IsPrefab ? Vector3.one : Size(Entity.Scale);
        set => Entity.Scale = new Vector(value.x, value.y, value.z);
    }
    static Vector3 Size(Vector scale) => new(scale.X, scale.Y, scale.Z);

    public Vector3 lossyScale
    {
        get
        {
            var scale = localScale;
            if (!IsPrefab)
                for (var above = Entity.Parent; above is not null; above = above.Parent)
                    scale.Scale(Size(above.Scale));
            return scale;
        }
    }

    public Vector3 forward { get => Entity.Forward.ToUnity(); set => rotation = Quaternion.LookRotation(value); }
    public Vector3 right { get => Entity.Right.ToUnity(); set => rotation = Quaternion.FromToRotation(Vector3.right, value); }
    public Vector3 up { get => Entity.Up.ToUnity(); set => rotation = Quaternion.FromToRotation(Vector3.up, value); }

    public void SetPositionAndRotation(Vector3 position, Quaternion rotation) => (this.position, this.rotation) = (position, rotation);
    public void SetLocalPositionAndRotation(Vector3 position, Quaternion rotation) => (localPosition, localRotation) = (position, rotation);
    public void GetPositionAndRotation(out Vector3 position, out Quaternion rotation) => (position, rotation) = (this.position, this.rotation);

    public void Translate(Vector3 way, Space relativeTo = Space.Self) =>
        position += relativeTo == Space.Self ? rotation * way : way;
    public void Translate(Vector3 way, Transform relativeTo) =>
        position += relativeTo ? relativeTo.rotation * way : way;
    public void Translate(float x, float y, float z, Space relativeTo = Space.Self) => Translate(new Vector3(x, y, z), relativeTo);

    public void Rotate(Vector3 degrees, Space relativeTo = Space.Self)
    {
        var turn = Quaternion.Euler(degrees);
        if (relativeTo == Space.Self)
            localRotation *= turn;
        else
            rotation = turn * rotation;
    }
    public void Rotate(float x, float y, float z, Space relativeTo = Space.Self) => Rotate(new Vector3(x, y, z), relativeTo);
    public void Rotate(Vector3 axis, float degrees, Space relativeTo = Space.Self)
    {
        var turn = Quaternion.AngleAxis(degrees, axis);
        if (relativeTo == Space.Self)
            localRotation *= turn;
        else
            rotation = turn * rotation;
    }

    public void RotateAround(Vector3 point, Vector3 axis, float degrees)
    {
        var turn = Quaternion.AngleAxis(degrees, axis);
        SetPositionAndRotation(point + turn * (position - point), turn * rotation);
    }

    public void LookAt(Vector3 place, Vector3? worldUp = null)
    {
        var way = place - position;
        if (way.sqrMagnitude > 0)
            rotation = Quaternion.LookRotation(way, worldUp);
    }
    public void LookAt(Transform target, Vector3? worldUp = null) => LookAt(target.position, worldUp);

    // ------------------------------------------------------- between two spaces

    public Vector3 TransformPoint(Vector3 point)
    {
        point = localRotation * Vector3.Scale(localScale, point) + localPosition;
        return parent is { } above ? above.TransformPoint(point) : point;
    }
    public Vector3 TransformPoint(float x, float y, float z) => TransformPoint(new Vector3(x, y, z));
    public Vector3 InverseTransformPoint(Vector3 point)
    {
        if (parent is { } above)
            point = above.InverseTransformPoint(point);
        var scale = localScale;
        point = Quaternion.Inverse(localRotation) * (point - localPosition);
        return new Vector3(Part(point.x, scale.x), Part(point.y, scale.y), Part(point.z, scale.z));
    }
    static float Part(float length, float scale) => scale == 0 ? 0 : length / scale;

    public Vector3 TransformDirection(Vector3 way) => rotation * way;
    public Vector3 TransformDirection(float x, float y, float z) => TransformDirection(new Vector3(x, y, z));
    public Vector3 InverseTransformDirection(Vector3 way) => Quaternion.Inverse(rotation) * way;
    public Vector3 TransformVector(Vector3 way) => TransformPoint(way) - TransformPoint(Vector3.zero);
    public Vector3 InverseTransformVector(Vector3 way) => InverseTransformPoint(way) - InverseTransformPoint(Vector3.zero);

    // ----------------------------------------------------------------- family

    public Transform parent
    {
        get => IsPrefab || Entity.Parent is not { } above ? null : new GameObject(above).transform;
        set => SetParent(value);
    }

    public void SetParent(Transform parent, bool worldPositionStays = true)
    {
        var above = IsGone(parent) ? null : parent;
        if (!worldPositionStays)
        {
            Entity.Parent = above?.Entity;
            return;
        }
        var (place, turn, size) = (position, rotation, lossyScale);
        Entity.Parent = above?.Entity;
        var scale = above?.lossyScale ?? Vector3.one;
        localScale = new Vector3(Part(size.x, scale.x), Part(size.y, scale.y), Part(size.z, scale.z));
        SetPositionAndRotation(place, turn);
    }

    public Transform root
    {
        get
        {
            var top = Entity;
            while (top.Parent is { } above)
                top = above;
            return new GameObject(top).transform;
        }
    }

    public int childCount => Entity.Children.Length;
    public Transform GetChild(int index)
    {
        var children = Entity.Children;
        return index >= 0 && index < children.Length
            ? new GameObject(children[index]).transform
            : throw new ScriptException($"`{name}` has {children.Length} children, so there is no number {index}");
    }
    public int GetSiblingIndex() => parent is { } above ? Array.IndexOf(above.Entity.Children, Entity) : 0;
    public void DetachChildren()
    {
        foreach (var child in Entity.Children)
            new GameObject(child).transform.SetParent(null);
    }
    public bool IsChildOf(Transform other)
    {
        for (var one = Entity; one is not null; one = one.Parent)
            if (one == other.Entity)
                return true;
        return false;
    }

    /// <summary>A child by its name, or "Arm/Hand" for one further inside.</summary>
    public Transform Find(string path)
    {
        var parts = path.Split('/', 2);
        foreach (var child in Entity.Children)
        {
            if (child.Name != parts[0])
                continue;
            var found = new GameObject(child).transform;
            if (parts.Length == 1)
                return found;
            if (found.Find(parts[1]) is { } inside)
                return inside;
        }
        return null;
    }

    public IEnumerator GetEnumerator()
    {
        foreach (var child in Entity.Children)
            yield return new GameObject(child).transform;
    }

    [Obsolete("Compare position with the one from the last frame.", true)]
    public bool hasChanged { get; set; }
    [Obsolete("In the interface, UiElement decides what is in front: Entity.SetComponent(\"UiElement\", …).", true)]
    public void SetAsLastSibling() { }
    [Obsolete("In the interface, UiElement decides what is in front: Entity.SetComponent(\"UiElement\", …).", true)]
    public void SetAsFirstSibling() { }
    [Obsolete("In the interface, UiElement decides what is in front: Entity.SetComponent(\"UiElement\", …).", true)]
    public void SetSiblingIndex(int index) { }
}

[Obsolete("Places in the interface belong to the component UiElement: Entity.SetComponent(\"UiElement\", …). See the guide about the interface.", true)]
public sealed class RectTransform : Transform
{
    RectTransform() : base(null) { }
}
