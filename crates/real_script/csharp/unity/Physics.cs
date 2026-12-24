using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;
using Sim = RealEngine.Physics;

namespace UnityEngine;

public enum ForceMode { Force = 0, Impulse = 1, VelocityChange = 2, Acceleration = 5 }
public enum ForceMode2D { Force, Impulse }
public enum RigidbodyType2D { Dynamic, Kinematic, Static }
public enum CollisionDetectionMode { Discrete, Continuous, ContinuousDynamic, ContinuousSpeculative }
public enum CollisionDetectionMode2D { Discrete, Continuous }
public enum RigidbodyInterpolation { None, Interpolate, Extrapolate }
public enum RigidbodyInterpolation2D { None, Interpolate, Extrapolate }
public enum QueryTriggerInteraction { UseGlobal, Ignore, Collide }

[Flags]
public enum RigidbodyConstraints
{
    None = 0, FreezePositionX = 2, FreezePositionY = 4, FreezePositionZ = 8, FreezePosition = 14,
    FreezeRotationX = 16, FreezeRotationY = 32, FreezeRotationZ = 64, FreezeRotation = 112, FreezeAll = 126,
}
[Flags]
public enum RigidbodyConstraints2D { None = 0, FreezePositionX = 1, FreezePositionY = 2, FreezePosition = 3, FreezeRotation = 4, FreezeAll = 7 }

/// <summary>
/// The layers of colliders as bits, in the inspector a number. The engine's
/// layers have no names. 0, which a new field has, hits everything except the
/// object of the script itself.
/// </summary>
[Serializable]
public struct LayerMask
{
    int bits;
    public int value { readonly get => bits; set => bits = value; }

    public static implicit operator int(LayerMask mask) => mask.bits;
    public static implicit operator LayerMask(int bits) => new() { bits = bits };

    const string NoNames = "Layers have no names here. Give the field [SerializeField] LayerMask a number in the inspector: 1 for the first layer, 2 for the second, 4 for the third. Leave it 0 to hit everything except the object itself.";
    [Obsolete(NoNames, true)] public static int GetMask(params string[] layerNames) => 0;
    [Obsolete(NoNames, true)] public static int NameToLayer(string layerName) => 0;
    [Obsolete(NoNames, true)] public static string LayerToName(int layer) => "";

    /// <summary>What an object's collider is a member of.</summary>
    internal static uint Of(Entity entity) => entity.GetComponent("Collider") is { IsNil: false } values
        ? (uint)values["layers"]["memberships"].Double : 1;
}

/// <summary>What Rigidbody and Rigidbody2D have in common.</summary>
public abstract class Body : Part
{
    [Obsolete("A body cannot be switched off. Set isKinematic to true, or use gameObject.SetActive(false).", true)]
    public override bool enabled { get => true; set { } }

    internal const string MassHelp = "The mass comes from the size of the Collider and its density. Change the density in the inspector, or push with ForceMode.VelocityChange, which does not ask for the mass.";
    /// <summary>In kilograms, from the collider and its density.</summary>
    internal float Weight => Entity.Mass is > 0 and var mass ? mass : 1;

    internal float DampingOf(string name) => Values[name].Number;

    public bool freezeRotation
    {
        get => Locked("lock_rotation")[2];
        set => Change(new { lock_rotation = new[] { value, value, value } });
    }
    internal bool[] Locked(string name) => Values[name].List.Select(one => one.Bool).ToArray();

    /// <summary>A single turn, in the engine's directions.</summary>
    internal void Twist(Vector torque)
    {
        var now = Entity.GetComponent("ExternalForces");
        var before = now.IsNil ? Vector.Zero : now["torque_impulse"].Vector;
        Entity.SetComponent("ExternalForces", new { torque_impulse = before + torque });
    }

    public bool IsSleeping() => Entity.Velocity == Vector.Zero && Entity.Spin == Vector.Zero;
    /// <summary>Bodies wake up by themselves here.</summary>
    public void WakeUp() { }
    [Obsolete("Bodies fall asleep by themselves. Set the velocity to zero to stop one.", true)]
    public void Sleep() { }
}

/// <summary>The engine's RigidBody in 3D.</summary>
public sealed class Rigidbody : Body
{
    public Vector3 velocity { get => Entity.Velocity.ToUnity(); set => Entity.Velocity = value.ToEngine(); }
    public Vector3 linearVelocity { get => velocity; set => velocity = value; }
    /// <summary>In radians per second.</summary>
    public Vector3 angularVelocity
    {
        get => Entity.Spin.AnglesToUnity() * Mathf.Deg2Rad;
        set => Entity.Spin = (value * Mathf.Rad2Deg).AnglesToEngine();
    }
    public float mass { get => Weight; [Obsolete(MassHelp, true)] set { } }
    public float drag { get => DampingOf("linear_damping"); set => Change(new { linear_damping = value }); }
    public float linearDamping { get => drag; set => drag = value; }
    public float angularDrag { get => DampingOf("angular_damping"); set => Change(new { angular_damping = value }); }
    public float angularDamping { get => angularDrag; set => angularDrag = value; }
    public bool useGravity { get => Values["gravity_scale"].Number != 0; set => Change(new { gravity_scale = value ? 1f : 0f }); }
    public bool isKinematic
    {
        get => Values["kind"].Text != "Dynamic";
        set => Change(new { kind = value ? "Kinematic" : "Dynamic" });
    }
    public Vector3 position { get => transform.position; set => transform.position = value; }
    public Quaternion rotation { get => transform.rotation; set => transform.rotation = value; }
    public CollisionDetectionMode collisionDetectionMode
    {
        get => Values["ccd"].Bool ? CollisionDetectionMode.Continuous : CollisionDetectionMode.Discrete;
        set => Change(new { ccd = value != CollisionDetectionMode.Discrete });
    }
    public RigidbodyInterpolation interpolation
    {
        get => Values["interpolate"].Bool ? RigidbodyInterpolation.Interpolate : RigidbodyInterpolation.None;
        set => Change(new { interpolate = value != RigidbodyInterpolation.None });
    }
    public RigidbodyConstraints constraints
    {
        get
        {
            var bits = 0;
            var all = Locked("lock_translation").Concat(Locked("lock_rotation")).ToArray();
            for (var i = 0; i < all.Length; i++)
                bits |= all[i] ? 2 << i : 0;
            return (RigidbodyConstraints)bits;
        }
        set
        {
            bool Has(RigidbodyConstraints one) => (value & one) != 0;
            Change(new
            {
                lock_translation = new[] { Has(RigidbodyConstraints.FreezePositionX), Has(RigidbodyConstraints.FreezePositionY), Has(RigidbodyConstraints.FreezePositionZ) },
                lock_rotation = new[] { Has(RigidbodyConstraints.FreezeRotationX), Has(RigidbodyConstraints.FreezeRotationY), Has(RigidbodyConstraints.FreezeRotationZ) },
            });
        }
    }
    [Obsolete("The engine finds the middle of the mass from the Collider. Move the Collider's offset instead.", true)]
    public Vector3 centerOfMass { get; set; }
    public Vector3 worldCenterOfMass => position;

    public void AddForce(Vector3 force, ForceMode mode = ForceMode.Force)
    {
        // A force lasts until the next step of physics, which is one fixed step.
        if (mode is ForceMode.Force or ForceMode.Acceleration)
            force *= Time.fixedDeltaTime;
        if (mode is ForceMode.Force or ForceMode.Impulse)
            Entity.Push(force.ToEngine());
        else
            velocity += force;
    }
    public void AddForce(float x, float y, float z, ForceMode mode = ForceMode.Force) => AddForce(new Vector3(x, y, z), mode);
    public void AddRelativeForce(Vector3 force, ForceMode mode = ForceMode.Force) => AddForce(rotation * force, mode);
    public void AddForceAtPosition(Vector3 force, Vector3 position, ForceMode mode = ForceMode.Force)
    {
        AddForce(force, mode);
        AddTorque(Vector3.Cross(position - worldCenterOfMass, force), mode);
    }
    public void AddTorque(Vector3 torque, ForceMode mode = ForceMode.Force)
    {
        if (mode is ForceMode.Force or ForceMode.Acceleration)
            torque *= Time.fixedDeltaTime;
        if (mode is ForceMode.Force or ForceMode.Impulse)
            Twist(torque.AnglesToEngine());
        else
            angularVelocity += torque;
    }
    public void AddTorque(float x, float y, float z, ForceMode mode = ForceMode.Force) => AddTorque(new Vector3(x, y, z), mode);
    public void AddRelativeTorque(Vector3 torque, ForceMode mode = ForceMode.Force) => AddTorque(rotation * torque, mode);

    public void AddExplosionForce(float force, Vector3 center, float radius, float upwards = 0, ForceMode mode = ForceMode.Force)
    {
        var way = position - center;
        var part = radius <= 0 ? 1 : 1 - way.magnitude / radius;
        if (part <= 0)
            return;
        way.y += upwards;
        AddForce((way.sqrMagnitude > 0 ? way.normalized : Vector3.up) * (force * part), mode);
    }

    public void MovePosition(Vector3 position) => this.position = position;
    public void MoveRotation(Quaternion rotation) => this.rotation = rotation;
    public Vector3 GetPointVelocity(Vector3 point) => velocity + Vector3.Cross(angularVelocity, point - worldCenterOfMass);
}

/// <summary>The engine's RigidBody with the Dimension D2.</summary>
public sealed class Rigidbody2D : Body
{
    /// <summary>What scripts give has no Z, and the layer in which an object is drawn stays.</summary>
    static Vector Flat(Vector2 v) => new(v.x, v.y);
    static Vector2 Flat(Vector v) => new(v.X, v.Y);

    public Vector2 velocity { get => Flat(Entity.Velocity); set => Entity.Velocity = Flat(value); }
    public Vector2 linearVelocity { get => velocity; set => velocity = value; }
    public float velocityX { get => velocity.x; set => velocity = new Vector2(value, velocity.y); }
    public float velocityY { get => velocity.y; set => velocity = new Vector2(velocity.x, value); }
    public float linearVelocityX { get => velocityX; set => velocityX = value; }
    public float linearVelocityY { get => velocityY; set => velocityY = value; }
    /// <summary>In degrees per second.</summary>
    public float angularVelocity { get => Entity.Spin.Z; set => Entity.Spin = new Vector(0, 0, value); }
    public float mass { get => Weight; [Obsolete(MassHelp, true)] set { } }
    public float drag { get => DampingOf("linear_damping"); set => Change(new { linear_damping = value }); }
    public float linearDamping { get => drag; set => drag = value; }
    public float angularDrag { get => DampingOf("angular_damping"); set => Change(new { angular_damping = value }); }
    public float angularDamping { get => angularDrag; set => angularDrag = value; }
    public float gravityScale { get => Values["gravity_scale"].Number; set => Change(new { gravity_scale = value }); }
    public RigidbodyType2D bodyType
    {
        get => Values["kind"].Text switch { "Dynamic" => RigidbodyType2D.Dynamic, "Fixed" => RigidbodyType2D.Static, _ => RigidbodyType2D.Kinematic };
        set => Change(new { kind = value == RigidbodyType2D.Static ? "Fixed" : value.ToString() });
    }
    public bool isKinematic
    {
        get => bodyType == RigidbodyType2D.Kinematic;
        set => bodyType = value ? RigidbodyType2D.Kinematic : RigidbodyType2D.Dynamic;
    }
    [Obsolete("Switch the Collider2D off, or use gameObject.SetActive(false).", true)]
    public bool simulated { get; set; }
    public Vector2 position
    {
        get => Flat(Entity.WorldPosition);
        set => Entity.WorldPosition = new Vector(value.x, value.y, Entity.WorldPosition.Z);
    }
    public float rotation { get => transform.eulerAngles.z; set => transform.rotation = Quaternion.Euler(0, 0, value); }
    public CollisionDetectionMode2D collisionDetectionMode
    {
        get => Values["ccd"].Bool ? CollisionDetectionMode2D.Continuous : CollisionDetectionMode2D.Discrete;
        set => Change(new { ccd = value == CollisionDetectionMode2D.Continuous });
    }
    public RigidbodyInterpolation2D interpolation
    {
        get => Values["interpolate"].Bool ? RigidbodyInterpolation2D.Interpolate : RigidbodyInterpolation2D.None;
        set => Change(new { interpolate = value != RigidbodyInterpolation2D.None });
    }
    public RigidbodyConstraints2D constraints
    {
        get
        {
            var (way, turn) = (Locked("lock_translation"), Locked("lock_rotation"));
            return (RigidbodyConstraints2D)((way[0] ? 1 : 0) | (way[1] ? 2 : 0) | (turn[2] ? 4 : 0));
        }
        set
        {
            bool Has(RigidbodyConstraints2D one) => (value & one) != 0;
            var turn = Has(RigidbodyConstraints2D.FreezeRotation);
            Change(new
            {
                lock_translation = new[] { Has(RigidbodyConstraints2D.FreezePositionX), Has(RigidbodyConstraints2D.FreezePositionY), false },
                lock_rotation = new[] { turn, turn, turn },
            });
        }
    }

    public void AddForce(Vector2 force, ForceMode2D mode = ForceMode2D.Force) =>
        Entity.Push(Flat(mode == ForceMode2D.Force ? force * Time.fixedDeltaTime : force));
    public void AddRelativeForce(Vector2 force, ForceMode2D mode = ForceMode2D.Force) => AddForce(transform.rotation * force, mode);
    public void AddForceAtPosition(Vector2 force, Vector2 position, ForceMode2D mode = ForceMode2D.Force)
    {
        AddForce(force, mode);
        var arm = position - this.position;
        AddTorque(arm.x * force.y - arm.y * force.x, mode);
    }
    public void AddTorque(float torque, ForceMode2D mode = ForceMode2D.Force) =>
        Twist(new Vector(0, 0, mode == ForceMode2D.Force ? torque * Time.fixedDeltaTime : torque));
    public void MovePosition(Vector2 position) => this.position = position;
    public void MoveRotation(float degrees) => rotation = degrees;
    public void SetRotation(float degrees) => rotation = degrees;
}

// ------------------------------------------------------------------ colliders

/// <summary>What all colliders have in common.</summary>
public abstract class AnyCollider : Part
{
    public bool isTrigger { get => Values["sensor"].Bool; set => Change(new { sensor = value }); }

    internal static Data ShapeOf(Data values) => values["shape"];
    internal float Get(string name) => Values["shape"][name].Number;
    internal void Set(string name, Data value) => Change(new { shape = new Dictionary<string, Data> { [name] = value } });

    internal Vector3 Middle { get => Values["offset"].Vector.ToUnity(); set => Change(new { offset = value.ToEngine() }); }

    /// <summary>The upright box around it in the world.</summary>
    public virtual Bounds bounds
    {
        get
        {
            var values = Values;
            var shape = values["shape"];
            Vector half = shape["type"].Text switch
            {
                "Box" => shape["size"].Vector / 2,
                "Sphere" => Vector.One * shape["radius"].Number,
                "Capsule" => new Vector(shape["radius"].Number, MathF.Max(shape["height"].Number / 2, shape["radius"].Number), shape["radius"].Number),
                _ => Farthest(shape[shape["type"].Text == "Mesh" ? "vertices" : "points"].List),
            };
            var middle = values["offset"].Vector.ToUnity();
            var around = new Bounds(transform.TransformPoint(middle), Vector3.zero);
            for (var corner = 0; corner < 8; corner++)
            {
                var side = new Vector3((corner & 1) == 0 ? -half.X : half.X, (corner & 2) == 0 ? -half.Y : half.Y, (corner & 4) == 0 ? -half.Z : half.Z);
                around.Encapsulate(transform.TransformPoint(middle + side));
            }
            return around;
        }
    }
    static Vector Farthest(List<Data> points)
    {
        var most = Vector.Zero;
        foreach (var point in points)
            most = new Vector(MathF.Max(most.X, MathF.Abs(point.Vector.X)), MathF.Max(most.Y, MathF.Abs(point.Vector.Y)), MathF.Max(most.Z, MathF.Abs(point.Vector.Z)));
        return most;
    }

    internal T BodyAbove<T>() where T : class => gameObject.GetComponentInParent<T>();

    /// <summary>The real type of a collider, or the character that walks with it.</summary>
    internal static AnyCollider Of(Entity entity)
    {
        var owner = new GameObject(entity);
        var found = Parts.On(owner, typeof(AnyCollider)).OfType<AnyCollider>().ToArray();
        return found.FirstOrDefault(one => one is not CharacterController) ?? found.FirstOrDefault();
    }
}

/// <summary>A collider in 3D.</summary>
public class Collider : AnyCollider
{
    public Rigidbody attachedRigidbody => BodyAbove<Rigidbody>();
    /// <summary>The nearest place in the box around it.</summary>
    public Vector3 ClosestPoint(Vector3 position) => bounds.ClosestPoint(position);
    public Vector3 ClosestPointOnBounds(Vector3 position) => bounds.ClosestPoint(position);
    public bool Raycast(Ray ray, out RaycastHit hitInfo, float maxDistance)
    {
        hitInfo = Physics.RaycastAll(ray, maxDistance, ~0, QueryTriggerInteraction.Collide).FirstOrDefault(hit => hit.collider == this);
        return hitInfo.collider;
    }
    [Obsolete("Friction and bounciness are the fields friction and restitution of the Collider: Entity.SetComponent(\"Collider\", new { friction = 0 }).", true)]
    public PhysicsMaterial material { get; set; }
    [Obsolete("Friction and bounciness are the fields friction and restitution of the Collider: Entity.SetComponent(\"Collider\", new { friction = 0 }).", true)]
    public PhysicsMaterial sharedMaterial { get; set; }
}
public sealed class BoxCollider : Collider
{
    // A size has no direction, so it is not mirrored.
    public Vector3 size
    {
        get => Values["shape"]["size"].Vector is var size ? new Vector3(size.X, size.Y, size.Z) : default;
        set => Set("size", new Vector(value.x, value.y, value.z));
    }
    public Vector3 center { get => Middle; set => Middle = value; }
}
public sealed class SphereCollider : Collider
{
    public float radius { get => Get("radius"); set => Set("radius", value); }
    public Vector3 center { get => Middle; set => Middle = value; }
}
public sealed class CapsuleCollider : Collider
{
    public float radius { get => Get("radius"); set => Set("radius", value); }
    public float height { get => Get("height"); set => Set("height", value); }
    public Vector3 center { get => Middle; set => Middle = value; }
    [Obsolete("Capsules stand upright. Turn an object inside of this one that has the Collider.", true)]
    public int direction { get; set; }
}
/// <summary>The engine's MeshCollider, which has the shape of the model.</summary>
public sealed class MeshCollider : Collider
{
    public override Bounds bounds => new(transform.position, transform.lossyScale);
    [Obsolete("It always has the shape of the object's own model.", true)]
    public Mesh sharedMesh { get; set; }
    [Obsolete("It always has the shape of the object's own model. For a simple one, use the engine's Collider with the shape Convex.", true)]
    public bool convex { get; set; }
}

/// <summary>A collider in 2D.</summary>
public class Collider2D : AnyCollider
{
    public Rigidbody2D attachedRigidbody => BodyAbove<Rigidbody2D>();
    public Vector2 offset { get => Middle; set => Middle = value; }
    public Vector2 ClosestPoint(Vector2 position) => bounds.ClosestPoint(new Vector3(position.x, position.y, bounds.center.z));
    public bool OverlapPoint(Vector2 point) => Physics2D.OverlapPointAll(point).Any(one => one == this);
    public bool IsTouching(Collider2D other) => Host.Now.IsTouching(Entity, other.Entity);
    /// <summary>Whether something in these layers touches it, or lies right under it.</summary>
    public bool IsTouchingLayers(int layerMask = ~0) =>
        Physics2D.OverlapBoxAll(bounds.center, (Vector2)bounds.size + Vector2.one * 0.04f, 0, layerMask).Any(one => one.Entity != Entity);
    [Obsolete("Friction and bounciness are the fields friction and restitution of the Collider: Entity.SetComponent(\"Collider\", new { friction = 0 }).", true)]
    public PhysicsMaterial2D sharedMaterial { get; set; }
}
public sealed class BoxCollider2D : Collider2D
{
    public Vector2 size
    {
        get => Values["shape"]["size"].Vector is var size ? new Vector2(size.X, size.Y) : default;
        set => Set("size", new Vector(value.x, value.y, 1));
    }
}
public sealed class CircleCollider2D : Collider2D
{
    public float radius { get => Get("radius"); set => Set("radius", value); }
}
public sealed class CapsuleCollider2D : Collider2D
{
    public Vector2 size
    {
        get => new(Get("radius") * 2, Get("height"));
        set => Change(new { shape = new { radius = value.x / 2, height = value.y } });
    }
}
public sealed class PolygonCollider2D : Collider2D;

/// <summary>
/// The engine's CharacterController. It moves with physics: what a script gives
/// to <see cref="Move"/> in one frame becomes a speed, and the object is there a
/// moment later.
/// </summary>
public sealed class CharacterController : Collider
{
    Data Shape => Entity.GetComponent("Collider") is { IsNil: false } values ? values["shape"]
        : throw new ScriptException("a CharacterController needs a Collider with the shape Capsule on the same object");
    void Resize(string name, float value) => Entity.SetComponent("Collider", new { shape = new Dictionary<string, Data> { [name] = value } });

    public bool isGrounded => Entity.Grounded;
    public Vector3 velocity => Entity.Velocity.ToUnity();
    public float height { get => Shape["height"].Number; set => Resize("height", value); }
    public float radius { get => Shape["radius"].Number; set => Resize("radius", value); }
    public Vector3 center
    {
        get => Entity.GetComponent("Collider")["offset"].Vector.ToUnity();
        set => Entity.SetComponent("Collider", new { offset = value.ToEngine() });
    }
    public float slopeLimit { get => Values["max_slope"].Number * Mathf.Rad2Deg; set => Change(new { max_slope = value * Mathf.Deg2Rad }); }
    public float stepOffset { get => Values["step_height"].Number; set => Change(new { step_height = value }); }
    public float skinWidth { get => Values["skin"].Number; set => Change(new { skin = value }); }
    public override Bounds bounds => Of(Entity) is { } solid and not CharacterController ? solid.bounds : new Bounds(transform.position, Vector3.zero);
    public CollisionFlags collisionFlags => isGrounded ? CollisionFlags.Below : CollisionFlags.None;

    /// <summary>Goes this far, without gravity. Several calls in one frame add up.</summary>
    public CollisionFlags Move(Vector3 motion)
    {
        Host.Now.Walk(Entity, motion.ToEngine());
        return collisionFlags;
    }

    /// <summary>Goes this fast along the ground. Gravity is added.</summary>
    public bool SimpleMove(Vector3 speed)
    {
        Entity.SetComponent("RigidBody", new { gravity_scale = 1f });
        Entity.Velocity = new Vector(speed.x, Entity.Velocity.Y, -speed.z);
        return isGrounded;
    }
}
[Flags]
public enum CollisionFlags { None = 0, Sides = 1, Above = 2, Below = 4 }

[Obsolete("Friction and bounciness are the fields friction and restitution of the Collider.", true)]
public sealed class PhysicsMaterial : Object { public float dynamicFriction, staticFriction, bounciness; }
[Obsolete("Friction and bounciness are the fields friction and restitution of the Collider.", true)]
public sealed class PhysicMaterial : Object { public float dynamicFriction, staticFriction, bounciness; }
[Obsolete("Friction and bounciness are the fields friction and restitution of the Collider.", true)]
public sealed class PhysicsMaterial2D : Object { public float friction, bounciness; }

// ----------------------------------------------------------------- collisions

static class NoContacts
{
    internal const string Help = "The engine does not say where two things touch. To find the ground, use Physics.Raycast or Physics2D.BoxCast downwards, which give a point and a normal.";
}

/// <summary>What OnCollisionEnter and its sisters are given.</summary>
public class Collision
{
    internal Entity Other;
    public GameObject gameObject => new(Other);
    public Transform transform => gameObject.transform;
    public Collider collider => AnyCollider.Of(Other) as Collider;
    public Rigidbody rigidbody => gameObject.GetComponent<Rigidbody>();
    /// <summary>How fast the other one came closer, from the speeds right before.</summary>
    public Vector3 relativeVelocity { get; internal set; }
    [Obsolete(NoContacts.Help, true)] public ContactPoint[] contacts => null;
    [Obsolete(NoContacts.Help, true)] public int contactCount => 0;
    [Obsolete(NoContacts.Help, true)] public ContactPoint GetContact(int index) => default;
    [Obsolete("Use relativeVelocity to know how hard it was.", true)] public Vector3 impulse => default;
}
public struct ContactPoint { public Vector3 point, normal; }

public class Collision2D
{
    internal Entity Other;
    public GameObject gameObject => new(Other);
    public Transform transform => gameObject.transform;
    public Collider2D collider => AnyCollider.Of(Other) as Collider2D;
    public Rigidbody2D rigidbody => gameObject.GetComponent<Rigidbody2D>();
    /// <summary>How fast the other one came closer, from the speeds right before.</summary>
    public Vector2 relativeVelocity { get; internal set; }
    [Obsolete(NoContacts.Help, true)] public ContactPoint2D[] contacts => null;
    [Obsolete(NoContacts.Help, true)] public int contactCount => 0;
    [Obsolete(NoContacts.Help, true)] public ContactPoint2D GetContact(int index) => default;
}
public struct ContactPoint2D { public Vector2 point, normal; }

// ------------------------------------------------------------------ questions

public struct RaycastHit
{
    internal Entity Part, Object;
    public Vector3 point { get; set; }
    public Vector3 normal { get; set; }
    public float distance { get; set; }
    public readonly Collider collider => Part is null ? null : AnyCollider.Of(Part) as Collider;
    public readonly Transform transform => Object is null ? null : new GameObject(Object).transform;
    public readonly Rigidbody rigidbody => Object is null ? null : new GameObject(Object).GetComponent<Rigidbody>();

    internal static RaycastHit From(RayHit hit) => new()
    {
        Part = hit.Collider,
        Object = hit.Object,
        point = hit.Point.ToUnity(),
        normal = hit.Normal.ToUnity(),
        distance = hit.Distance,
    };
}

public struct RaycastHit2D
{
    internal Entity Part, Object;
    public Vector2 point { get; set; }
    public Vector2 normal { get; set; }
    public Vector2 centroid { get; set; }
    public float distance { get; set; }
    public float fraction { get; set; }
    public readonly Collider2D collider => Part is null ? null : AnyCollider.Of(Part) as Collider2D;
    public readonly Transform transform => Object is null ? null : new GameObject(Object).transform;
    public readonly Rigidbody2D rigidbody => Object is null ? null : new GameObject(Object).GetComponent<Rigidbody2D>();
    public static implicit operator bool(RaycastHit2D hit) => hit.Part is not null;

    internal static RaycastHit2D From(RayHit hit, Vector2 from, Vector2 way, float most) => hit == null ? default : new()
    {
        Part = hit.Collider,
        Object = hit.Object,
        point = hit.Point.ToUnity(),
        normal = hit.Normal.ToUnity(),
        centroid = from + way.normalized * hit.Distance,
        distance = hit.Distance,
        fraction = most > 0 ? hit.Distance / most : 0,
    };
}

static class Query
{
    /// <summary>The engine counts with large numbers better than with infinite ones.</summary>
    internal static float Far(float distance) => MathF.Min(distance, 100000);

    /// <summary>What to look for, and whom to leave out.</summary>
    internal static (uint? Mask, Entity Ignore) Of(int mask) => mask == 0 ? (null, Host.Now.Running) : ((uint)mask, null);

    /// <summary>Unity's own usual: rays hit triggers.</summary>
    internal static bool Sensors(QueryTriggerInteraction how) => how != QueryTriggerInteraction.Ignore;

    internal static T[] Colliders<T>(Entity[] found) where T : class => found.Select(AnyCollider.Of).OfType<T>().ToArray();
    internal static int Fill<T>(T[] from, T[] into)
    {
        var count = Math.Min(from.Length, into.Length);
        Array.Copy(from, into, count);
        return count;
    }
}

public static class Physics
{
    public const int DefaultRaycastLayers = ~0, AllLayers = ~0, IgnoreRaycastLayer = 4;

    public static Vector3 gravity
    {
        get => Host.Now.Gravity;
        set => Sim.SetGravity((Host.Now.Gravity = value).ToEngine());
    }

    public static bool Raycast(Vector3 origin, Vector3 direction, out RaycastHit hitInfo, float maxDistance = Mathf.Infinity,
        int layerMask = ~0, QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal)
    {
        var all = RaycastAll(origin, direction, maxDistance, layerMask, triggers);
        hitInfo = all.FirstOrDefault();
        return all.Length > 0;
    }
    public static bool Raycast(Vector3 origin, Vector3 direction, float maxDistance = Mathf.Infinity, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) => Raycast(origin, direction, out _, maxDistance, layerMask, triggers);
    public static bool Raycast(Ray ray, out RaycastHit hitInfo, float maxDistance = Mathf.Infinity, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) => Raycast(ray.origin, ray.direction, out hitInfo, maxDistance, layerMask, triggers);
    public static bool Raycast(Ray ray, float maxDistance = Mathf.Infinity, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) => Raycast(ray, out _, maxDistance, layerMask, triggers);
    public static bool Linecast(Vector3 start, Vector3 end, out RaycastHit hitInfo, int layerMask = ~0) =>
        Raycast(start, end - start, out hitInfo, Vector3.Distance(start, end), layerMask);
    public static bool Linecast(Vector3 start, Vector3 end, int layerMask = ~0) => Linecast(start, end, out _, layerMask);

    /// <summary>Nearest first. What a ray starts in does not count.</summary>
    public static RaycastHit[] RaycastAll(Vector3 origin, Vector3 direction, float maxDistance = Mathf.Infinity, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Sim.RaycastAll(origin.ToEngine(), direction.normalized.ToEngine(), Query.Far(maxDistance), mask, Query.Sensors(triggers), ignore)
            .Where(hit => hit.Distance > 0).Select(RaycastHit.From).ToArray();
    }
    public static RaycastHit[] RaycastAll(Ray ray, float maxDistance = Mathf.Infinity, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) => RaycastAll(ray.origin, ray.direction, maxDistance, layerMask, triggers);
    public static int RaycastNonAlloc(Ray ray, RaycastHit[] results, float maxDistance = Mathf.Infinity, int layerMask = ~0) =>
        Query.Fill(RaycastAll(ray, maxDistance, layerMask), results);
    public static int RaycastNonAlloc(Vector3 origin, Vector3 direction, RaycastHit[] results, float maxDistance = Mathf.Infinity, int layerMask = ~0) =>
        Query.Fill(RaycastAll(origin, direction, maxDistance, layerMask), results);

    /// <summary>Unlike a ray, this also leaves out the object of the script itself, in which such a ball usually starts.</summary>
    public static bool SphereCast(Vector3 origin, float radius, Vector3 direction, out RaycastHit hitInfo, float maxDistance = Mathf.Infinity,
        int layerMask = ~0, QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) =>
        Found(Sim.Sweep(radius, origin.ToEngine(), direction.normalized.ToEngine(), Query.Far(maxDistance), Query.Of(layerMask).Mask, Query.Sensors(triggers), Host.Now.Running), out hitInfo);
    public static bool SphereCast(Ray ray, float radius, out RaycastHit hitInfo, float maxDistance = Mathf.Infinity, int layerMask = ~0) =>
        SphereCast(ray.origin, radius, ray.direction, out hitInfo, maxDistance, layerMask);
    public static bool SphereCast(Ray ray, float radius, float maxDistance = Mathf.Infinity, int layerMask = ~0) =>
        SphereCast(ray, radius, out _, maxDistance, layerMask);
    public static bool BoxCast(Vector3 center, Vector3 halfExtents, Vector3 direction, out RaycastHit hitInfo, Quaternion? orientation = null,
        float maxDistance = Mathf.Infinity, int layerMask = ~0, QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) =>
        Found(Sim.Sweep(Size(halfExtents * 2), center.ToEngine(), direction.normalized.ToEngine(), Query.Far(maxDistance), Query.Of(layerMask).Mask,
            Query.Sensors(triggers), Host.Now.Running, orientation?.AnglesToEngine()), out hitInfo);
    public static bool BoxCast(Vector3 center, Vector3 halfExtents, Vector3 direction, Quaternion? orientation = null,
        float maxDistance = Mathf.Infinity, int layerMask = ~0) => BoxCast(center, halfExtents, direction, out _, orientation, maxDistance, layerMask);

    static bool Found(RayHit hit, out RaycastHit hitInfo)
    {
        hitInfo = hit == null ? default : RaycastHit.From(hit);
        return hit != null;
    }
    static Vector Size(Vector3 size) => new(size.x, size.y, size.z);

    public static Collider[] OverlapSphere(Vector3 position, float radius, int layerMask = ~0, QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Query.Colliders<Collider>(Sim.Overlap(radius, position.ToEngine(), mask, Query.Sensors(triggers), ignore));
    }
    public static int OverlapSphereNonAlloc(Vector3 position, float radius, Collider[] results, int layerMask = ~0) =>
        Query.Fill(OverlapSphere(position, radius, layerMask), results);
    public static bool CheckSphere(Vector3 position, float radius, int layerMask = ~0, QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal) =>
        OverlapSphere(position, radius, layerMask, triggers).Length > 0;
    public static Collider[] OverlapBox(Vector3 center, Vector3 halfExtents, Quaternion? orientation = null, int layerMask = ~0,
        QueryTriggerInteraction triggers = QueryTriggerInteraction.UseGlobal)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Query.Colliders<Collider>(Sim.Overlap(Size(halfExtents * 2), center.ToEngine(), mask, Query.Sensors(triggers), ignore, orientation?.AnglesToEngine()));
    }
    public static bool CheckBox(Vector3 center, Vector3 halfExtents, Quaternion? orientation = null, int layerMask = ~0) =>
        OverlapBox(center, halfExtents, orientation, layerMask).Length > 0;

    const string NoCapsule = "There is no cast with a capsule. Use SphereCast or BoxCast.";
    [Obsolete(NoCapsule, true)] public static bool CapsuleCast(Vector3 a, Vector3 b, float radius, Vector3 direction, float maxDistance = 0, int layerMask = 0) => false;
    [Obsolete(NoCapsule, true)] public static bool CapsuleCast(Vector3 a, Vector3 b, float radius, Vector3 direction, out RaycastHit hit, float maxDistance = 0, int layerMask = 0) { hit = default; return false; }
    [Obsolete("There is no such question for a capsule. Use OverlapSphere or OverlapBox.", true)] public static Collider[] OverlapCapsule(Vector3 a, Vector3 b, float radius, int layerMask = 0) => null;
    [Obsolete("Use Physics.RaycastAll or OverlapSphere along the way.", true)] public static RaycastHit[] SphereCastAll(Vector3 origin, float radius, Vector3 direction, float maxDistance = 0, int layerMask = 0) => null;
    const string Layers = "Set the layers of the Collider instead: its field layers has memberships and a mask, in the inspector or with Entity.SetComponent.";
    [Obsolete(Layers, true)] public static void IgnoreCollision(Collider a, Collider b, bool ignore = true) { }
    [Obsolete(Layers, true)] public static void IgnoreLayerCollision(int a, int b, bool ignore = true) { }
}

public static class Physics2D
{
    public const int DefaultRaycastLayers = ~0, AllLayers = ~0, IgnoreRaycastLayer = 4;

    public static Vector2 gravity { get => Physics.gravity; set => Physics.gravity = value; }

    public static RaycastHit2D Raycast(Vector2 origin, Vector2 direction, float distance = Mathf.Infinity, int layerMask = ~0) =>
        RaycastAll(origin, direction, distance, layerMask).FirstOrDefault();
    public static RaycastHit2D[] RaycastAll(Vector2 origin, Vector2 direction, float distance = Mathf.Infinity, int layerMask = ~0)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Sim.RaycastAll(Place(origin), Place(direction.normalized), Query.Far(distance), mask, true, ignore)
            .Select(hit => RaycastHit2D.From(hit, origin, direction, distance)).ToArray();
    }
    public static RaycastHit2D Linecast(Vector2 start, Vector2 end, int layerMask = ~0) => Raycast(start, end - start, Vector2.Distance(start, end), layerMask);

    /// <summary>Leaves out the object of the script itself, in which such a box usually starts.</summary>
    public static RaycastHit2D BoxCast(Vector2 origin, Vector2 size, float angle, Vector2 direction, float distance = Mathf.Infinity, int layerMask = ~0) =>
        RaycastHit2D.From(Sim.Sweep(Box(size), Place(origin), Place(direction.normalized), Query.Far(distance), Query.Of(layerMask).Mask, true, Host.Now.Running, new Vector(0, 0, angle)), origin, direction, distance);
    public static RaycastHit2D CircleCast(Vector2 origin, float radius, Vector2 direction, float distance = Mathf.Infinity, int layerMask = ~0) =>
        RaycastHit2D.From(Sim.Sweep(radius, Place(origin), Place(direction.normalized), Query.Far(distance), Query.Of(layerMask).Mask, true, Host.Now.Running), origin, direction, distance);

    static Vector Place(Vector2 place) => new(place.x, place.y);
    static Vector Box(Vector2 size) => new(size.x, size.y, 1);

    public static Collider2D[] OverlapCircleAll(Vector2 point, float radius, int layerMask = ~0)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Query.Colliders<Collider2D>(Sim.Overlap(radius, Place(point), mask, true, ignore));
    }
    public static Collider2D OverlapCircle(Vector2 point, float radius, int layerMask = ~0) => OverlapCircleAll(point, radius, layerMask).FirstOrDefault();
    public static int OverlapCircleNonAlloc(Vector2 point, float radius, Collider2D[] results, int layerMask = ~0) =>
        Query.Fill(OverlapCircleAll(point, radius, layerMask), results);
    public static Collider2D[] OverlapBoxAll(Vector2 point, Vector2 size, float angle, int layerMask = ~0)
    {
        var (mask, ignore) = Query.Of(layerMask);
        return Query.Colliders<Collider2D>(Sim.Overlap(Box(size), Place(point), mask, true, ignore, new Vector(0, 0, angle)));
    }
    public static Collider2D OverlapBox(Vector2 point, Vector2 size, float angle, int layerMask = ~0) => OverlapBoxAll(point, size, angle, layerMask).FirstOrDefault();
    public static Collider2D[] OverlapAreaAll(Vector2 a, Vector2 b, int layerMask = ~0) =>
        OverlapBoxAll((a + b) / 2, new Vector2(Mathf.Abs(a.x - b.x), Mathf.Abs(a.y - b.y)), 0, layerMask);
    public static Collider2D OverlapArea(Vector2 a, Vector2 b, int layerMask = ~0) => OverlapAreaAll(a, b, layerMask).FirstOrDefault();
    public static Collider2D[] OverlapPointAll(Vector2 point, int layerMask = ~0) => OverlapCircleAll(point, 0.001f, layerMask);
    public static Collider2D OverlapPoint(Vector2 point, int layerMask = ~0) => OverlapPointAll(point, layerMask).FirstOrDefault();

    const string Layers = "Set the layers of the Collider instead: its field layers has memberships and a mask, in the inspector or with Entity.SetComponent.";
    [Obsolete(Layers, true)] public static void IgnoreCollision(Collider2D a, Collider2D b, bool ignore = true) { }
    [Obsolete(Layers, true)] public static void IgnoreLayerCollision(int a, int b, bool ignore = true) { }
}
