// Looks out of a plane, and leans and climbs with it. Hangar.cs knows where
// that is for each plane.
public class Cockpit : View
{
    public string target = "Player";
    public Vector eyes = new(0, 1.98f, -1.2f); // from the middle of the plane, on the ground
    public float down = 4; // degrees that the pilot looks down

    public override void Fit(Vector eyes, float distance) => this.eyes = eyes;

    public override void Update(float dt)
    {
        var plane = Find(target);
        if (!active || plane == null)
            return;
        Entity.Position = plane.Position + plane.Right * eyes.X + plane.Up * eyes.Y - plane.Forward * eyes.Z;
        Entity.Rotation = plane.Rotation;
        Entity.Turn(new Vector(-down, 0, 0));
    }
}
