// Stays behind a plane and looks where it flies. It leans a little with the plane.
public class FlyCamera : View
{
    public string target = "Player";
    public float distance = 14; // meters behind
    public float height = 4;
    public float softness = 0.2f; // seconds to catch up
    public float lean = 0.3f; // how much it leans with the plane, from 0 to 1

    Vector? before;
    float bank;

    public override void Fit(Vector eyes, float distance) => this.distance = distance;

    public override void Update(float dt)
    {
        var plane = Find(target);
        if (!active || plane == null)
        {
            before = null;
            return;
        }
        // Where it flies and where it points are not the same.
        var way = plane.Forward;
        if (plane.AirSpeed > 8)
            way = way.Lerp(plane.Velocity.Normalized, 0.6f).Normalized;
        var part = 1 - MathF.Exp(-dt / softness);
        if (before is { } last)
            way = last.Lerp(way, part);
        // Straight up there is no left and right, so it never looks quite so high.
        way.Y = Math.Clamp(way.Y, -0.9f, 0.9f);
        way = way.Normalized;
        before = way;
        bank += (plane.Bank * lean - bank) * part;

        var middle = plane.Position + Vector.Up * 1.5f;
        var away = Vector.Up * height - way * distance;
        // Never inside a hill or under water.
        var hit = Physics.Raycast(middle, away, away.Length, plane);
        if (hit != null)
            away = away.Normalized * MathF.Max(hit.Distance - 0.5f, 3);
        var place = middle + away;
        place.Y = MathF.Max(place.Y, 1);
        Entity.Position = place;
        Entity.LookAt(middle + way * distance);
        Entity.Turn(new Vector(0, 0, -bank));
    }
}
