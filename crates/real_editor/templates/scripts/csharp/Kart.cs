// Drives a car. The component "CarPhysics" does the hard part: springs, grip and
// slides. This only tells it what the player wants. A "Car" inside it shows
// its wheels where they really are.
public class Kart : Script
{
    public bool active = true; // Garage.cs turns this off while the player chooses
    public bool twoD = false; // seen from above in a 2D game
    public float lowest = -10; // further down, the car has fallen off the world

    Vector home, heading;

    public override void Start()
    {
        home = Entity.Position;
        heading = Entity.Rotation;
    }

    public override void FixedUpdate(float dt)
    {
        if (active)
        {
            var (throttle, steer, handbrake) = Controls.Drive();
            Entity.Drive(throttle, steer, handbrake);
        }
        else
            Entity.Drive(0, 0, true); // it waits
        if (!twoD && Entity.Position.Y < lowest)
            Back();
    }

    public override void Update(float dt)
    {
        if (active && Controls.Restart())
            Back();
        var shown = Find("Speed");
        if (shown != null)
            shown.Text = $"{MathF.Round(MathF.Abs(Entity.CarSpeed) * 3.6f)} km/h";
    }

    // To where it started.
    void Back()
    {
        Entity.Rotation = heading;
        Entity.Teleport(home);
    }
}
