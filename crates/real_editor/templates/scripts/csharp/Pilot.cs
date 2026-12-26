// Tells the player what to do next: how to take off, when the wings stall, and
// to land in the end. Belongs to the text that shows it.
public class Pilot : Script
{
    public string target = "Player";
    public string rings = "Ring"; // what there is to collect

    bool flew;

    string Says(Entity plane)
    {
        var flies = plane.Script<Plane>();
        if (flies.Crashed)
        {
            flew = false;
            return null;
        }
        if (flies.Lost)
            return "Nothing but water out there. Turning back";
        var stall = plane.GetComponent("PlanePhysics")["stall_speed"].Number;
        var all = FindAll(rings).Length == 0;
        if (plane.Grounded)
        {
            if (flew && all)
                return Input.Touch() ? "What a landing!" : "What a landing! Press R to fly again";
            if (plane.AirSpeed > stall * 1.05f && flies.Throttle > 0.5f)
                return Input.Touch() ? "Now hold the arrow up to take off" : "Now hold the up arrow to take off";
            if (flies.Throttle < 0.9f && !flew)
                return Input.Touch() ? "Hold the plus for full throttle" : "Hold W for full throttle";
            return null;
        }
        // Off the ground for good, and not only over a bump.
        flew |= plane.Position.Y > 6;
        if (plane.Stalled > 0.5f)
            return "Too slow! Let the nose sink, and more throttle";
        return all ? "All rings! Now land on the runway" : null;
    }

    public override void Update(float dt)
    {
        var plane = Find(target);
        var says = plane == null ? null : Says(plane);
        Entity.Visible = says != null;
        if (says != null)
            Entity.Text = says;
    }
}
