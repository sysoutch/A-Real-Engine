// Runs and jumps in a 2D world seen from the side. Needs a CharacterController.
public class Run : Script
{
    public float speed = 7; // meters per second
    public float jump = 11;

    Vector home;
    bool jumpAsked;

    public override void Start() => home = Entity.Position;

    // A key press lasts one frame, so it is remembered for the next physics step.
    public override void Update(float dt) => jumpAsked |= Controls.Jump();

    // Movement belongs here, because it runs in step with the physics.
    public override void FixedUpdate(float dt)
    {
        var up = Entity.Velocity.Y;
        if (jumpAsked && Entity.Grounded)
        {
            up = jump;
            Audio.Play("jump", variation: 0.1f);
        }
        jumpAsked = false;
        Entity.Velocity = new Vector(Controls.Move().X * speed, up);

        // Fell off the world: back to the start.
        if (Entity.Position.Y < -12)
            Entity.Teleport(home);
    }
}
