// Flies an airplane. The component "PlanePhysics" does the hard part: wings that
// only carry when air flows over them, and that stall when it is too slow.
// This only tells it what the player wants. An "Airplane" on it or inside it
// moves its propeller and rudders by itself.
public class Plane : Script
{
    public bool twoD = false; // seen from the side in a 2D game
    public bool invert = false; // up and down the other way around, like the stick of a real one
    public float faster = 0.7f; // how much of the throttle a second changes
    public float bump = 9; // a crash, if it gets this much slower at once, in meters per second
    public float far = 600; // meters from the start; from there on the plane turns back by itself
    public float sea = -0.3f; // lower than this it is in the water
    public float hum = 0.6f; // how loud the engine is

    // These are for the other scripts.
    public Vector Home { get; private set; }
    public Vector Heading { get; private set; }
    public float Throttle { get; private set; }
    public bool Lost { get; private set; }
    public bool Crashed { get; private set; }

    Vector wreck; // the place where it crashed
    Vector before; // its velocity
    float engine, waits;

    public override void Start()
    {
        Home = Entity.Position;
        Heading = Entity.Rotation;
    }

    public override void FixedUpdate(float dt)
    {
        if (Crashed)
        {
            // It stays where it is, or sinks.
            if (wreck.Y < 0)
                wreck.Y -= dt;
            Entity.Teleport(wreck);
            Entity.Fly(0, 0, 0);
            return;
        }
        var now = Entity.Velocity;
        if (now.Distance(before) > bump)
        {
            Crash("explosion", "explosion");
            return;
        }
        if (Entity.Position.Y < sea)
        {
            Crash("splash", "hit");
            return;
        }
        before = now;

        var (pitch, roll, yaw, more, brake) = Controls.Fly();
        if (invert)
            pitch = -pitch;
        Throttle = Math.Clamp(Throttle + more * faster * dt, 0, 1);

        // Out over the open sea there is nothing, so the plane leans towards home.
        var away = Entity.Position - Home;
        away.Y = 0;
        Lost = away.Length > far;
        if (Lost && away.Dot(now) >= 0)
        {
            if (twoD)
                pitch = 1; // half a loop
            else
                roll = Entity.Right.Dot(away) > 0 ? -0.8f : 0.8f;
        }

        // The flaps come out by themselves, to land and take off slowly.
        var slow = Entity.AirSpeed < Entity.GetComponent("PlanePhysics")["stall_speed"].Number * 1.5f;
        var flaps = slow && (Throttle < 0.6f || Entity.Grounded);
        Entity.Fly(Throttle, pitch, roll, yaw, flaps ? 1 : 0, brake || (Throttle == 0 && more < 0));
    }

    public override void Update(float dt)
    {
        if (Controls.Restart())
            Back();
        else if (Crashed)
        {
            waits -= dt;
            if (waits < 0)
                Back();
        }
        // The engine needs a moment to follow, and so does its sound.
        engine += ((Crashed ? 0 : Throttle) - engine) * (1 - MathF.Exp(-dt * 2.5f));
        var speed = Entity.AirSpeed;
        Entity.Tune(
            volume: Crashed ? 0 : hum * (0.25f + 0.6f * engine),
            pitch: 0.55f + 0.45f * engine + speed * 0.004f);
        var shown = Find("Flight");
        if (shown != null)
        {
            var height = MathF.Max(0, Entity.Position.Y - Home.Y);
            shown.Text = $"{MathF.Round(speed * 3.6f)} km/h\n{MathF.Round(height)} m high";
            Find("Throttle").Value = Throttle;
        }
    }

    void Crash(string effect, string sound)
    {
        wreck = Entity.Position;
        Crashed = true;
        waits = 1.6f;
        Throttle = 0;
        Particles.Play(effect, wreck + Vector.Up, scale: 3);
        Particles.Play("smoke", wreck + Vector.Up, scale: 3);
        Audio.Play(sound);
    }

    // To where it started.
    void Back()
    {
        Crashed = false;
        Throttle = 0;
        before = Vector.Zero;
        Entity.Rotation = Heading;
        Entity.Teleport(Home);
        Entity.Fly(0, 0, 0);
    }
}
