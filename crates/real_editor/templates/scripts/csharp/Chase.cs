// Stays behind a kart and turns with it. In a drift it looks where the kart goes,
// so that one sees the kart from the side.
public class Chase : View
{
    public string target = "Player";
    public float distance = 8; // meters behind
    public float height = 3.5f;
    public float softness = 0.12f; // seconds to catch up
    public float drift = 0.5f; // how much it looks where the kart goes, from 0 to 1

    Vector? before;

    // Without up and down, so that bumps do not shake the picture.
    static Vector Level(Vector way) => new(way.X, 0, way.Z);

    public override void Update(float dt)
    {
        var kart = Find(target);
        if (!active || kart == null)
        {
            before = null;
            return;
        }
        var way = Level(kart.Forward).Normalized;
        var moves = Level(kart.Velocity);
        if (moves.Length > 4 && moves.Dot(way) > 0)
            way = way.Lerp(moves.Normalized, drift).Normalized;
        var part = 1 - MathF.Exp(-dt / softness);
        // A kart that lies on its nose points nowhere.
        if (way.Length > 0.5f)
            before = before is { } last ? last.Lerp(way, part).Normalized : way;
        if (before is not { } now)
            return;
        var behind = kart.Position - now * distance + Vector.Up * height;
        // Fast karts must not get away, but up and down stays soft.
        var from = Entity.Position.Y;
        behind.Y = from + (behind.Y - from) * part;
        Entity.Position = behind;
        Entity.LookAt(new Vector(kart.Position.X, behind.Y - height + 1, kart.Position.Z));
    }
}
