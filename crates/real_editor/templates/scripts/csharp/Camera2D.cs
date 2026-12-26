// Keeps the player in the picture of a 2D game.
public class Camera2D : View
{
    public string target = "Player";
    public float softness = 0.15f; // seconds to catch up
    public float ahead = 0; // seconds to look ahead, to where the player goes
    public float lowest = -10000; // how low the camera goes

    public override void Update(float dt)
    {
        var player = Find(target);
        if (!active || player == null)
            return;
        var goal = player.Position + player.Velocity * ahead;
        goal.Y = MathF.Max(goal.Y, lowest);
        goal.Z = Entity.Position.Z;
        Entity.Position = Entity.Position.Lerp(goal, 1 - MathF.Exp(-dt / softness));
    }
}
