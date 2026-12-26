// A text that counts what is left of something, such as coins or targets.
// When nothing is left, R or a tap on the text starts the scene again.
public class Counter : Script
{
    public string count = "Coin"; // the name of the objects
    public string label = "Coins left";
    public string done = "All collected! Press R or tap here to play again";

    int left;

    public override void Update(float dt)
    {
        left = FindAll(count).Length;
        if (left > 0)
        {
            Entity.Text = $"{label}: {left}";
            return;
        }
        Entity.Text = done;
        if (Input.KeyPressed("r") || Input.PadPressed("start"))
            Scene.Restart();
    }

    public override void OnClick(Entity button)
    {
        if (left == 0)
            Scene.Restart();
    }
}
