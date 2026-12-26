// Walks in a 2D world seen from above. Needs a RigidBody without gravity.
public class Walk2D : Script
{
    public float speed = 6; // meters per second

    public override void FixedUpdate(float dt) => Entity.Velocity = Controls.Move() * speed;
}
