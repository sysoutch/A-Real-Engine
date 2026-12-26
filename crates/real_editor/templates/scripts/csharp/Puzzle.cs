// A text that says how many crates stand on a mark, and when all do.
public class Puzzle : Script
{
    public bool twoD = false; // squares lie on X and Y instead of X and Z
    public string done = "Solved! Press R or tap here to play again";

    bool IsOnAMark(Entity crate, Entity[] marks) => marks.Any(mark =>
    {
        var apart = crate.Position - mark.Position;
        // Marks lie below the crates.
        if (twoD)
            apart.Z = 0;
        else
            apart.Y = 0;
        return apart.Length < 0.2f;
    });

    public override void Update(float dt)
    {
        var crates = FindAll("Crate");
        var marks = FindAll("Mark");
        var placed = crates.Count(crate => IsOnAMark(crate, marks));
        Entity.Text = placed == crates.Length ? done : $"In place: {placed} of {crates.Length}";
        if (Input.KeyPressed("r") || Input.PadPressed("start"))
            Scene.Restart();
    }

    public override void OnClick(Entity button) => Scene.Restart();
}
