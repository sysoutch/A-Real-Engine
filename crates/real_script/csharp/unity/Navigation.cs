// Unity's NavMeshAgent and what belongs to it, on top of the engine's NavAgent.
using System;
using System.Linq;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine.AI;

/// <summary>The engine's NavAgent. Where it can walk is worked out by itself.</summary>
public sealed class NavMeshAgent : Part
{
    WalkState Now => Entity.WalkState ?? new WalkState(false, false, false, true, false, false, null, 0, default, []);
    float Get(string name) => Values[name].Number;

    public float speed { get => Get("speed"); set => Change(new { speed = value }); }
    public float acceleration { get => Get("acceleration"); set => Change(new { acceleration = value }); }
    /// <summary>In degrees per second.</summary>
    public float angularSpeed
    {
        get => (updateRotation ? Get("turning") : Host.Now.Turning[Entity.Id]) * Mathf.Rad2Deg;
        set
        {
            if (updateRotation)
                Change(new { turning = value * Mathf.Deg2Rad });
            else
                Host.Now.Turning[Entity.Id] = value * Mathf.Deg2Rad;
        }
    }
    public float stoppingDistance { get => Get("stop_distance"); set => Change(new { stop_distance = value }); }
    public float radius { get => Get("radius"); set => Change(new { radius = value }); }
    public float height { get => Get("height"); set => Change(new { height = value }); }
    /// <summary>Whether it turns to where it walks.</summary>
    public bool updateRotation
    {
        get => !Host.Now.Turning.ContainsKey(Entity.Id);
        set
        {
            if (value == updateRotation)
                return;
            if (!value)
            {
                Host.Now.Turning[Entity.Id] = Get("turning");
                Change(new { turning = 0f });
            }
            else if (Host.Now.Turning.Remove(Entity.Id, out var turning))
                Change(new { turning });
        }
    }
    public ObstacleAvoidanceType obstacleAvoidanceType
    {
        get => Values["avoid"].Bool ? ObstacleAvoidanceType.HighQualityObstacleAvoidance : ObstacleAvoidanceType.NoObstacleAvoidance;
        set => Change(new { avoid = value != ObstacleAvoidanceType.NoObstacleAvoidance });
    }

    public Vector3 destination
    {
        get => Now.Goal?.ToUnity() ?? transform.position;
        set => SetDestination(value);
    }
    public bool SetDestination(Vector3 target)
    {
        // In Unity an agent that was stopped does not go on by itself.
        var rests = Now.Paused;
        Entity.WalkTo(target.ToEngine());
        if (rests)
            Entity.PauseWalking(true);
        return true;
    }
    public bool isStopped { get => Now.Paused; set => Entity.PauseWalking(value); }
    public void ResetPath() => Entity.StopWalking();
    [Obsolete("Write isStopped = true.")] public void Stop() => isStopped = true;
    [Obsolete("Write isStopped = false.")] public void Resume() => isStopped = false;

    /// <summary>Whether its way is still being worked out.</summary>
    public bool pathPending => Now is { Searching: true, Points.Length: 0 };
    public bool hasPath => Now is { Arrived: false, Goal: not null, Points.Length: > 0 };
    public float remainingDistance => Now is var now && now.Arrived ? MathF.Min(now.Left, stoppingDistance) : now.Searching && now.Points.Length == 0 ? Mathf.Infinity : now.Left;
    public NavMeshPathStatus pathStatus => Now is var now && (now.Reachable || now.Goal is null) ? NavMeshPathStatus.PathComplete
        : now.Points.Length > 0 ? NavMeshPathStatus.PathPartial : NavMeshPathStatus.PathInvalid;
    /// <summary>The way that is still ahead.</summary>
    public NavMeshPath path
    {
        get => new() { corners = [transform.position, .. Now.Points.Select(point => point.ToUnity())], status = pathStatus };
        set => SetPath(value);
    }
    public bool SetPath(NavMeshPath path) => path.corners.Length > 0 && SetDestination(path.corners[^1]);
    public bool CalculatePath(Vector3 targetPosition, NavMeshPath path) => NavMesh.Find(transform.position, targetPosition, path, Entity);
    public Vector3 steeringTarget => Now.Points is [var next, ..] ? next.ToUnity() : transform.position;

    /// <summary>How fast it goes. It starts to go this fast at once when it is set, and then on to its goal.</summary>
    public Vector3 velocity
    {
        get => Now.Velocity.ToUnity();
        [Obsolete("Agents decide themselves how fast they go. Change speed, or push the object with isStopped = true.", true)] set { }
    }
    public Vector3 desiredVelocity => isStopped || !Now.Walking ? Vector3.zero : (steeringTarget - transform.position).normalized * speed;
    public Vector3 nextPosition { get => transform.position; [Obsolete("Agents move their object themselves. Use Warp to put it somewhere else.", true)] set { } }

    /// <summary>Puts it somewhere else, if there is ground.</summary>
    public bool Warp(Vector3 newPosition)
    {
        if (RealEngine.Nav.Nearest(newPosition.ToEngine(), 2, Entity) is null)
            return false;
        Entity.Teleport(newPosition.ToEngine());
        Entity.StopWalking();
        return true;
    }
    public bool Raycast(Vector3 targetPosition, out NavMeshHit hit) => NavMesh.Cast(transform.position, targetPosition, out hit, Entity);
    public bool isOnNavMesh => RealEngine.Nav.Nearest(transform.position.ToEngine(), height + radius, Entity) is not null;
    public bool isOnOffMeshLink => Now.Crossing;
    public bool autoTraverseOffMeshLink => true;

    const string Links = "Agents cross every NavLink by themselves.";
    [Obsolete(Links, true)] public void CompleteOffMeshLink() { }
    [Obsolete("It always stops at its goal. Leave this out.", true)] public bool autoBraking { get; set; }
    [Obsolete("It always looks for another way when something changes. Leave this out.", true)] public bool autoRepath { get; set; }
    [Obsolete("All agents make room for each other. Leave this out.", true)] public int avoidancePriority { get; set; }
    [Obsolete("There is one kind of ground. NavObstacle keeps agents away from a place.", true)] public int areaMask { get; set; }
    [Obsolete("The agent finds out how high its object is above the ground. Leave this out.", true)] public float baseOffset { get; set; }
    [Obsolete("The agent moves its object. Take enabled = false to do it yourself, and ask NavMesh.CalculatePath for the way.", true)] public bool updatePosition { get; set; }
    [Obsolete("Agents only turn around their upright axis. Leave this out.", true)] public bool updateUpAxis { get; set; }
}

public enum ObstacleAvoidanceType { NoObstacleAvoidance, LowQualityObstacleAvoidance, MedQualityObstacleAvoidance, GoodQualityObstacleAvoidance, HighQualityObstacleAvoidance }

/// <summary>The engine's NavObstacle.</summary>
public sealed class NavMeshObstacle : Part
{
    /// <summary>Whether ways lead around it while it stands still. Otherwise agents only step aside.</summary>
    public bool carving { get => Values["blocks"].Text == "Wall"; set => Change(new { blocks = value ? "Wall" : "Avoid" }); }
    /// <summary>Zero stands for the colliders of the object.</summary>
    public Vector3 size
    {
        get => Values["size"].Vector is var size ? new Vector3(size.X, size.Y, size.Z) : default;
        set => Change(new { size = new Vector(value.x, value.y, value.z) });
    }
    public float height { get => size.y; set => size = new Vector3(size.x, value, size.z); }
    public float radius { get => size.x / 2; set => size = new Vector3(value * 2, size.y, value * 2); }
    [Obsolete("Its box is around the middle of the object. Put it on an object of its own to move it.", true)] public Vector3 center { get; set; }
    [Obsolete("It is a box, or has the shape of the object's colliders when its size is zero.", true)] public int shape { get; set; }
    [Obsolete("It counts as standing still after 0.4 seconds. Leave this out.", true)] public float carvingTimeToStationary { get; set; }
}

public enum NavMeshPathStatus { PathComplete, PathPartial, PathInvalid }

public sealed class NavMeshPath
{
    public Vector3[] corners { get; internal set; } = [];
    public NavMeshPathStatus status { get; internal set; } = NavMeshPathStatus.PathInvalid;
    public void ClearCorners() => (corners, status) = ([], NavMeshPathStatus.PathInvalid);
    public int GetCornersNonAlloc(Vector3[] results)
    {
        var count = Math.Min(results.Length, corners.Length);
        Array.Copy(corners, results, count);
        return count;
    }
}

public struct NavMeshHit
{
    public Vector3 position { get; set; }
    public Vector3 normal { get; set; }
    public float distance { get; set; }
    public int mask { get; set; }
    public bool hit { get; set; }
}

/// <summary>Where agents can walk, for the size of the first one in the scene.</summary>
public static class NavMesh
{
    public const int AllAreas = -1;

    public static bool SamplePosition(Vector3 sourcePosition, out NavMeshHit hit, float maxDistance, int areaMask)
    {
        var place = RealEngine.Nav.Nearest(sourcePosition.ToEngine(), maxDistance)?.ToUnity();
        hit = place is { } found
            ? new NavMeshHit { position = found, normal = Vector3.up, distance = Vector3.Distance(sourcePosition, found), mask = 1, hit = true }
            : new NavMeshHit { distance = Mathf.Infinity };
        return hit.hit;
    }
    public static bool CalculatePath(Vector3 sourcePosition, Vector3 targetPosition, int areaMask, NavMeshPath path) =>
        Find(sourcePosition, targetPosition, path, null);
    /// <summary>Whether a wall or an edge is between two places on the ground.</summary>
    public static bool Raycast(Vector3 sourcePosition, Vector3 targetPosition, out NavMeshHit hit, int areaMask) =>
        Cast(sourcePosition, targetPosition, out hit, null);

    internal static bool Find(Vector3 from, Vector3 to, NavMeshPath path, Entity agent)
    {
        path.ClearCorners();
        if (RealEngine.Nav.Path(from.ToEngine(), to.ToEngine(), agent) is not { } way)
            return false;
        path.corners = way.Points.Select(point => point.ToUnity()).ToArray();
        path.status = way.Complete ? NavMeshPathStatus.PathComplete : NavMeshPathStatus.PathPartial;
        return true;
    }
    internal static bool Cast(Vector3 from, Vector3 to, out NavMeshHit hit, Entity agent)
    {
        var end = RealEngine.Nav.Ray(from.ToEngine(), to.ToEngine(), agent)?.ToUnity();
        var place = end ?? to;
        hit = new NavMeshHit { position = place, distance = Vector3.Distance(from, place), mask = 1, hit = end is not null };
        return hit.hit;
    }
    [Obsolete("There is one kind of ground. Use NavMesh.AllAreas.", true)] public static int GetAreaFromName(string areaName) => -1;
}
