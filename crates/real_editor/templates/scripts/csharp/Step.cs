// Moves from square to square, and pushes crates. Walls and crates need a
// Collider, so that the player can ask what is on a square.
public class Step : Script
{
    public float seconds = 0.12f; // for one step
    public bool twoD = false; // squares lie on X and Y instead of X and Z

    bool moving;

    // The object that fills a square, or null.
    static Entity At(Vector place, Entity ignore) =>
        Physics.At(place).FirstOrDefault(thing => thing != ignore);

    void Slide(Entity thing, Vector to)
    {
        var from = thing.Position;
        moving = true;
        Tween(seconds, part => thing.Position = from.Lerp(to, part), ease: "linear", done: () => moving = false);
    }

    public override void Update(float dt)
    {
        if (moving)
            return;
        var want = Controls.Move();
        var (x, y) = (0, 0);
        if (MathF.Abs(want.X) > 0.5f)
            x = MathF.Sign(want.X);
        else if (MathF.Abs(want.Y) > 0.5f)
            y = MathF.Sign(want.Y);
        else
            return;

        var step = twoD ? new Vector(x, y, 0) : new Vector(x, 0, -y);
        var to = Entity.Position + step;
        var there = At(to, Entity);
        if (there != null)
        {
            // A crate moves if the square behind it is free.
            if (there.Name != "Crate" || At(to + step, there) != null)
                return;
            Slide(there, there.Position + step);
            Audio.Play("click");
        }
        Slide(Entity, to);
    }
}
