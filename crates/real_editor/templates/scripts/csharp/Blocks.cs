// Builds with blocks on a grid of one meter. The left mouse button puts a
// block where the player points, the right one takes a block away.
public class Blocks : Script
{
    public string block = "prefabs/block.prefab.ron";
    public float reach = 8; // meters from the player, while the mouse turns the camera

    // The middle of the grid cell that a place is in.
    static Vector Cell(Vector place) =>
        new(MathF.Floor(place.X + 0.5f), MathF.Floor(place.Y) + 0.5f, MathF.Floor(place.Z + 0.5f));

    public override void Update(float dt)
    {
        var (put, take) = Controls.Build();
        if (!put && !take)
            return;
        var ray = Aim.Ray();
        var hit = Physics.Raycast(ray.Origin, ray.Direction, 200, Entity);
        if (hit == null)
            return;
        // The camera may stand behind the player, so it is not what counts.
        var feet = Entity.Position;
        if (Aim.Looks() && hit.Point.Distance(feet) > reach)
            return;
        if (take)
        {
            if (hit.Object.Name == "Block")
            {
                Audio.Play("hit", variation: 0.2f);
                hit.Object.Destroy();
            }
            return;
        }
        // Half a block away from the surface is inside the free cell next to it.
        var place = Cell(hit.Point + hit.Normal * 0.5f);
        // Not where the player stands.
        var away = place - feet;
        if (MathF.Abs(away.X) < 1 && MathF.Abs(away.Z) < 1 && MathF.Abs(away.Y) < 1.5f)
            return;
        Spawn(block, place);
        Audio.Play("click");
    }
}
