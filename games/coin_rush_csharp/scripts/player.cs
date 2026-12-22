public class Player : Script
{
    public float speed = 6; // meters per second
    public float jump = 8;
    public float deepest = -0.4f; // in water, below this it cannot stand any more

    Vector home;
    Entity hero;
    Vector facing = new(0, 0, 1);
    float falling;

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
        var want = new Vector(0, 0, 0);
        var up = Entity.Velocity.Y;
        if (Game.Playing)
        {
            want = Input.Direction() * speed;
            if (Entity.Grounded && (Input.KeyPressed("space") || Input.PadPressed("a")))
            {
                up = jump;
                Audio.Play("jump", variation: 0.1f);
            }
        }
        Entity.Velocity = new Vector(want.X, up, -want.Y);

        // A puff where it lands.
        var feet = Entity.Position - Vector.Up * 0.95f;
        if (Entity.Grounded && falling < -4 && feet.Y > -0.3f)
            Particles.Play("dust", feet, scale: 0.6f);
        falling = Entity.Velocity.Y;

        if (Entity.Position.Y < deepest)
            Hurt("splash");
    }

    // Called by the chaser too. Back to the start, but the coins stay collected.
    public void Hurt(string effect)
    {
        Particles.Play(effect, Entity.Position, scale: effect == "explosion" ? 0.6f : 1);
        Audio.Play("explosion");
        Entity.Teleport(home);
    }
}
