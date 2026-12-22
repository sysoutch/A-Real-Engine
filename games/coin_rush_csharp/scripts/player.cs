public class Player : Script
{
    public float speed = 6; // meters per second
    public float jump = 8;

    Vector home;
    Entity hero;
    Vector facing = new(0, 0, 1);

    public override void Start()
    {
        home = Entity.Position;
        hero = Entity.Children[0];
    }

    // The hero turns to where the player runs. Which animation it shows is
    // decided by its AnimationStates.
    public override void Update(float dt)
    {
        var way = Entity.Velocity;
        way.Y = 0;
        if (way.Length > 0.3f)
            facing = facing.Lerp(way.Normalized, MathF.Min(dt * 12, 1));
        if (facing.Length > 0.05f)
        {
            var feet = Entity.Position - Vector.Up;
            // Models look towards us, but LookAt turns the back side to us.
            hero.LookAt(feet - facing);
        }
    }

    // Movement belongs here, because it runs in step with the physics.
    public override void FixedUpdate(float dt)
    {
        var want = Input.Direction() * speed;
        var up = Entity.Velocity.Y;
        if (Entity.Grounded && (Input.KeyPressed("space") || Input.PadPressed("a")))
        {
            up = jump;
            Audio.Play("jump", variation: 0.1f);
        }
        Entity.Velocity = new Vector(want.X, up, -want.Y);

        if (Entity.Position.Y < -8)
            Hurt();
    }

    // Called by the chaser.
    public void Hurt()
    {
        Particles.Play("explosion", Entity.Position, scale: 0.6f);
        Audio.Play("explosion");
        Entity.Teleport(home);
    }
}
