public class Chaser : Script
{
    public float speed = 2.5f; // meters per second
    public float rest = 2; // seconds before it starts, and after it caught the player

    double waitUntil;

    public override void Start() => waitUntil = Time.Now() + rest;

    public override void FixedUpdate(float dt)
    {
        var player = Find("Player");
        if (player == null || Time.Now() < waitUntil)
            return;
        var way = player.Position - Entity.Position;
        way.Y = 0;
        var velocity = way.Normalized * speed;
        velocity.Y = Entity.Velocity.Y;
        Entity.Velocity = velocity;
    }

    public override void OnTouch(Entity other)
    {
        if (other.Script<Player>() is { } player && Time.Now() >= waitUntil)
        {
            player.Hurt();
            waitUntil = Time.Now() + rest;
        }
    }
}
