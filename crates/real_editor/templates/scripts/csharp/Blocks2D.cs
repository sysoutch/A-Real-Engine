// Builds with blocks on a grid. The left mouse button or a finger puts a block
// at that place, the right mouse button takes a block away.
public class Blocks2D : Script
{
    public string block = "prefabs/block.prefab.ron";

    public override void Update(float dt)
    {
        var (put, take) = Controls.Build();
        if (!put && !take)
            return;
        var mouse = Camera.Mouse();
        var place = new Vector(MathF.Floor(mouse.X + 0.5f), MathF.Floor(mouse.Y + 0.5f));
        var there = Physics.At(place);
        if (take)
        {
            foreach (var thing in there.Where(thing => thing.Name == "Block"))
            {
                Audio.Play("hit", variation: 0.2f);
                thing.Destroy();
            }
        }
        else if (there.Length == 0)
        {
            Spawn(block, place);
            Audio.Play("click");
        }
    }
}
