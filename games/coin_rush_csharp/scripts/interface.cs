// Belongs to the object that everything on the screen is inside of, so it hears
// about all buttons.
public class Interface : Script
{
    bool won;

    public override void Start()
    {
        Find("Volume").Value = Game.Volume;
        // A page in a browser cannot end itself.
        Find("Quit").Visible = Platform() != "web";
        if (Game.Started)
            Close();
        else
            Open("Coin rush", "Play");
    }

    void Open(string title, string button)
    {
        Find("Title").Text = title;
        Find("Play").Text = button;
        Find("Menu").Visible = true;
        Find("Pause").Visible = false;
        Time.SetSpeed(0);
    }

    void Close()
    {
        Find("Menu").Visible = false;
        Find("Pause").Visible = true;
        Time.SetSpeed(1);
    }

    // Called by the camera after the fireworks.
    public void Win()
    {
        won = true;
        Open("You win!", "Play again");
    }

    public override void Update(float dt)
    {
        Find("Coins").Text = $"Coins left: {Game.CoinsLeft}";
        if (!Input.KeyPressed("escape") && !Input.PadPressed("start"))
            return;
        if (!Find("Menu").Visible)
            Open("Paused", "Go on");
        else if (Game.Started && !won)
            Close();
    }

    public override void OnClick(Entity button)
    {
        Audio.Play("click");
        if (button.Name == "Pause")
        {
            Open("Paused", "Go on");
        }
        else if (button.Name == "Quit")
        {
            Quit();
        }
        else if (won)
        {
            Scene.Restart();
        }
        else
        {
            Game.Started = true;
            Close();
        }
    }

    public override void OnChange(Entity bar, float value)
    {
        Find("Volume label").Icon = value == 0 ? "speaker-x" : value < 0.5f ? "speaker-low" : "speaker-high";
        Game.Volume = value;
        Audio.SetVolume("effects", value);
        Audio.SetVolume("interface", value);
    }
}
