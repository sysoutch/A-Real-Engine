// Shoots at the mouse, or at the place a finger touches.
public class Shoot2D : Script
{
    public string bullet = "prefabs/bullet.prefab.ron";
    public float speed = 18; // meters per second
    public float pause = 0.2f; // seconds between two shots

    double nextShot;

    public override void Update(float dt)
    {
        if (!Controls.Fire() || Time.Now() < nextShot)
            return;
        nextShot = Time.Now() + pause;

        var from = Entity.Position;
        var way = Camera.Mouse() - from;
        way.Z = 0;
        way = way.Normalized;
        // Starts beside the player, so that it does not hit them.
        Spawn(bullet, from + way).Velocity = way * speed;
        Audio.Play("hit", volume: 0.5f, variation: 0.2f);
    }
}
