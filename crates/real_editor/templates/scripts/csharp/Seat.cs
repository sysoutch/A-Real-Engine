// Looks ahead from a car: over the steering wheel of a kart, or over the hood.
// Garage.cs knows where that is.
public class Seat : View
{
    public string target = "Player";
    public float height = 0.77f; // above the middle of the car
    public float ahead = -0.25f; // ahead of its middle, or behind it
    public float down = 0.25f; // how far down it looks, in meters per meter ahead

    public override bool Inside => true;

    public override void Fit(Vector eyes, float distance) => (height, ahead) = (eyes.Y, eyes.Z);

    public override void Update(float dt)
    {
        var kart = Find(target);
        if (!active || kart == null)
            return;
        var place = kart.Position + kart.Forward * ahead + kart.Up * height;
        Entity.Position = place;
        Entity.LookAt(place + kart.Forward - kart.Up * down);
    }
}
