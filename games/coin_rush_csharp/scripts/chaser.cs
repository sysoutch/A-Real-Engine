public class Chaser : Script
{
    public float speed = 2.5f; // meters per second
    public float rest = 2; // seconds before it starts, and after it caught the player

    Vector home;
    Entity face;
    float waited;

    public override void Start()
    {
        home = Entity.Position;
        face = Entity.Children[1];
    }

    // The ball rolls, but its face always looks at the player.
    public override void Update(float dt)
    {
        if (Find("Player") is not { } player)
            return;
        var way = player.Position - Entity.Position;
        way.Y = 0;
        face.LookAt(Entity.Position + way);
    }

    public override void FixedUpdate(float dt)
    {
        if (Find("Player") is not { } player || !Game.Playing)
            return;
        waited += dt;
        if (waited < rest)
            return;
        var way = player.Position - Entity.Position;
        way.Y = 0;
        var velocity = way.Normalized * speed;
        velocity.Y = Entity.Velocity.Y;
        Entity.Velocity = velocity;

        if (Entity.Position.Y < -4)
            Entity.Teleport(home);
    }

    public override void OnTouch(Entity other)
    {
        if (other.Script<Player>() is { } player && Game.Playing && waited >= rest)
        {
            player.Hurt("explosion");
            waited = 0;
        }
    }
}
