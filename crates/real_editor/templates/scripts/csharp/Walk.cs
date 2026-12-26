// Walks and jumps in a 3D world. Needs a CharacterController. With Swimming and
// Climbing on the same object, the velocity moves it in water and up walls too.
public class Walk : Script
{
    public float speed = 6; // meters per second
    public float jump = 8;
    public bool sideOnly = false; // for games seen from the side: only left and right

    Vector home;
    Entity body;
    bool jumpAsked;

    public override void Start()
    {
        home = Entity.Position;
        body = Entity.Children[0];
    }

    // Forward and right as the camera sees them, flat on the ground.
    static (Vector Forward, Vector Right) CameraAxes()
    {
        var view = Find("Camera");
        if (view == null)
            return (Vector.Forward, Vector.Right);
        var (forward, right) = (view.Forward, view.Right);
        // A camera that looks straight down has no forward: use the top of the picture.
        if (MathF.Abs(forward.Y) > 0.95f)
            forward = view.Up;
        forward.Y = 0;
        right.Y = 0;
        return (forward.Normalized, right.Normalized);
    }

    // A key press lasts one frame, so it is remembered for the next physics step.
    public override void Update(float dt) => jumpAsked |= Controls.Jump();

    // Movement belongs here, because it runs in step with the physics.
    public override void FixedUpdate(float dt)
    {
        var want = Controls.Move();
        var way = new Vector(want.X, 0, 0);
        if (!sideOnly)
        {
            var (forward, right) = CameraAxes();
            way = right * want.X + forward * want.Y;
        }

        var up = Entity.Velocity.Y;
        // A jump also lets go of a wall and leaps out of the water.
        if (jumpAsked && (Entity.Grounded || Entity.Climbing || Entity.Swimming))
        {
            up = jump;
            Audio.Play("jump", variation: 0.1f);
        }
        jumpAsked = false;
        if (Entity.Swimming && Controls.Dive())
            up = -speed * 0.5f;
        Entity.Velocity = new Vector(way.X * speed, up, way.Z * speed);

        if (way.Length > 0.1f)
            body.LookAt(Entity.Position + way);
        // Fell off the world: back to the start.
        if (Entity.Position.Y < -10)
            Entity.Teleport(home);
    }
}
