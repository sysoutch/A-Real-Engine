// Shoots where the player points. Hold the left mouse button or the right
// trigger.
public class Shoot : Script
{
    public string bullet = "prefabs/bullet.prefab.ron";
    public float speed = 30; // meters per second
    public float pause = 0.2f; // seconds between two shots
    public float range = 60; // meters

    double nextShot;

    public override void Update(float dt)
    {
        if (!Controls.Fire() || Time.Now() < nextShot)
            return;
        nextShot = Time.Now() + pause;

        var from = Entity.Position + Vector.Up * 0.4f;
        Vector way;
        if (Aim.Looks())
        {
            // At what is in the middle of the screen, which is not straight ahead
            // of the player when the camera stands behind them.
            var (origin, direction) = Aim.Ray();
            var hit = Physics.Raycast(origin, direction, range, Entity);
            way = (hit?.Point ?? origin + direction * range) - from;
        }
        else
        {
            way = Aim.OnGround(from.Y) - from;
            way.Y = 0;
        }
        way = way.Normalized;
        // Starts in front of the player, so that it does not hit them.
        Spawn(bullet, from + way).Velocity = way * speed;
        Audio.Play("hit", volume: 0.5f, variation: 0.2f);
    }
}
