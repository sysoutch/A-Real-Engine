// Follows the player from a fixed angle: from the side, from above, or from a
// corner. The offset decides which.
public class Follow : View
{
    public string target = "Player";
    public Vector offset = new(0, 18, 3); // from the player to the camera
    public float softness = 0.15f; // seconds to catch up
    public float height = 0; // looks at a place this far above the middle of the player

    public override void Update(float dt)
    {
        var player = Find(target);
        if (!active || player == null)
            return;
        var part = 1 - MathF.Exp(-dt / softness);
        Entity.Position = Entity.Position.Lerp(player.Position + offset + Vector.Up * height, part);
        // Always the same angle, also while it catches up.
        Entity.LookAt(Entity.Position - offset);
    }
}
