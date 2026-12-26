// Sleeps at its place until the player comes close, and then follows around
// every wall. Who gets caught is back at the start. Needs a NavAgent.
public class Slime : Script
{
    public float sight = 7; // meters
    public float reach = 1.3f; // how close is caught
    public float hops = 9; // how quickly it hops

    Entity body, player;
    Vector home, size, floor, beginning;
    bool awake;
    float time, said;

    public override void Start()
    {
        home = Entity.Position;
        body = Entity.Children[0];
        size = body.Scale;
        floor = body.Position;
        player = Find("Player");
        beginning = player.Position;
    }

    public override void Update(float dt)
    {
        var far = player.Position.Distance(Entity.Position);
        if (awake)
        {
            if (far < reach)
                Catch();
            else if (far > sight * 2)
                GoHome();
        }
        else if (far < sight)
        {
            awake = true;
            Entity.WalkTo(player);
            Audio.Play("jump", pitch: 0.6f);
        }
        Hop(dt);
        if (said > 0)
        {
            said -= dt;
            // Signs use the same box, and hide it when one leaves them.
            var message = Find("Message");
            message.Text = "The slime got you! It loses you if you run.";
            message.Visible = said > 0;
        }
    }

    void Catch()
    {
        Audio.Play("jump", pitch: 0.4f);
        player.Teleport(beginning);
        said = 3;
        GoHome();
    }

    void GoHome()
    {
        awake = false;
        Entity.WalkTo(home);
    }

    // Its body is stretched and squashed while it walks, and breathes at rest.
    void Hop(float dt)
    {
        var moves = Entity.Walking;
        time += dt * (moves ? hops : 2);
        var wave = MathF.Sin(time);
        var much = moves ? 0.16f : 0.05f;
        var tall = 1 + wave * much;
        var wide = 1 - wave * much * 0.5f;
        body.Scale = size * new Vector(wide, tall, wide);
        // Its underside stays on the ground, or jumps a bit.
        var up = moves ? MathF.Max(wave, 0) * 0.25f : 0;
        body.Position = floor + Vector.Up * ((tall - 1) * 0.4f + up);
    }
}
