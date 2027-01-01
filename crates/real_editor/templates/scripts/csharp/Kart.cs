// Drives a car. The component "CarPhysics" does the hard part: springs, grip and
// slides. This only tells it what the player wants. A "Car" inside it shows
// its wheels where they really are.
public class Kart : Script
{
    public bool active = true; // Garage.cs turns this off while the player chooses
    public bool twoD = false; // seen from above in a 2D game
    public float lowest = -10; // further down, the car has fallen off the world
    public float sinks = 0.8f; // seconds in the water until it is back on land

    const float Deep = 0.4f; // meters of water above the middle of the car
    const float Slow = 1; // meters per second: a car that stands in the water does not get out
    const float Ends = 2; // meters from its middle to its nose and its tail
    const float Dry = 1; // meters above the water that count as land
    const float Apart = 0.5f; // seconds between two places on land that it keeps
    const int Kept = 3; // it goes back to the oldest of so many, well before the shore

    (Vector place, Vector heading) home;
    readonly List<(Vector place, Vector heading)> land = new();
    float since, wet;

    public override void Start() => home = (Entity.Position, Entity.Rotation);

    public override void FixedUpdate(float dt)
    {
        if (active)
        {
            var throttle = Actions.Value("Vehicle/Throttle");
            var steer = Actions.Value("Vehicle/Steer");
            var handbrake = Actions.Held("Vehicle/Handbrake");
            Entity.Drive(throttle, steer, handbrake);
        }
        else
            Entity.Drive(0, 0, true); // it waits
        if (!twoD)
            KeepOnLand(dt);
    }

    void KeepOnLand(float dt)
    {
        var place = Entity.Position;
        var water = Water.Height(place);
        var deep = place.Y < water - Deep;
        // On the shore, its tail can be under water while its middle is not.
        var bottom = place.Y - MathF.Abs(Entity.Forward.Y) * Ends;
        var stands = bottom < water && MathF.Abs(Entity.CarSpeed) < Slow;
        if (deep || stands)
        {
            if (deep && wet == 0)
                Particles.Play("splash", new Vector(place.X, water.Value, place.Z), scale: 2);
            wet += dt;
        }
        else
            wet = 0;
        if (place.Y < lowest || wet > sinks)
        {
            Back(land.Count > 0 ? land[0] : home);
            return;
        }
        since += dt;
        var dry = water == null || place.Y > water + Dry;
        if (since > Apart && dry && Entity.Grounded && Entity.Up.Y > 0.8f)
        {
            since = 0;
            land.Add((place, Entity.Rotation));
            if (land.Count > Kept)
                land.RemoveAt(0);
        }
    }

    public override void Update(float dt)
    {
        if (active && Actions.Pressed("Restart"))
            Back(home);
        var shown = Find("Speed");
        if (shown != null)
            shown.Text = $"{MathF.Round(MathF.Abs(Entity.CarSpeed) * 3.6f)} km/h";
    }

    // To where it started, or was last on land.
    void Back((Vector place, Vector heading) to)
    {
        Entity.Rotation = to.heading;
        Entity.Teleport(to.place);
        land.Clear();
        since = wet = 0;
    }
}
