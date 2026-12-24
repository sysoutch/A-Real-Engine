// Belongs to the object that everything on the screen is inside of, so it hears
// about all buttons.
public class Interface : Script
{
    const string Help = "Collect all coins, and do not let the spiky ball catch you.";

    bool won;
    int coins;
    float seconds;
    string style;

    static string Clock(float seconds) => $"{(int)seconds / 60}:{(int)seconds % 60:00}";

    public override void Start()
    {
        Find("Volume").Value = Game.Volume;
        // A page in a browser cannot end itself.
        Find("Quit").Visible = Platform() != "web";
        // On a phone there are buttons on the screen instead of keys.
        Find("Keys").Visible = !Input.Touch();
        if (Game.Started)
            Close();
        else
            Open("Coin rush", Help, "Play");
    }

    // Marks the style in use. A web page around the game can change it too.
    void ShowStyle()
    {
        if (style == Style.Get())
            return;
        style = Style.Get();
        Find("Stylized").SetComponent("UiPanel", new { border = style == "stylized" ? 2 : 0 });
        Find("Low poly").SetComponent("UiPanel", new { border = style == "low poly" ? 2 : 0 });
    }

    void Open(string title, string help, string button)
    {
        Game.Playing = false;
        Find("Title").Text = title;
        Find("Help").Text = help;
        Find("Play").Text = button;
        Find("Menu").Visible = true;
        Find("Status").Visible = Game.Started;
        Find("Pause").Visible = false;
        // Before and after a round, the world goes on behind the menu.
        Time.SetSpeed(Game.Started && !won ? 0 : 1);
    }

    void Close()
    {
        Game.Playing = true;
        Find("Menu").Visible = false;
        Find("Status").Visible = true;
        Find("Pause").Visible = true;
        Time.SetSpeed(1);
    }

    // Called by the camera after the party.
    public void Win()
    {
        won = true;
        var help = $"All coins in {Clock(seconds)}. " + Game.Best switch
        {
            null => "Can you do it faster?",
            { } best when seconds < best => "That is your fastest round!",
            { } best => $"Your fastest round took {Clock(best)}.",
        };
        Game.Best = MathF.Min(Game.Best ?? seconds, seconds);
        Open("You win!", help, "Play again");
    }

    public override void Update(float dt)
    {
        ShowStyle();
        if (Game.Playing)
            seconds += dt;
        coins = Math.Max(coins, Game.CoinsLeft);
        Find("Coins").Text = $"{coins - Game.CoinsLeft} / {coins}";
        Find("Time").Text = Clock(seconds);
        if (!Input.KeyPressed("escape") && !Input.PadPressed("start"))
            return;
        if (Game.Playing)
            Open("Paused", Help, "Go on");
        else if (Game.Started && Find("Menu").Visible && !won)
            Close();
    }

    public override void OnClick(Entity button)
    {
        Audio.Play("click");
        if (button.Name == "Pause")
        {
            // Not during the party after the last coin.
            if (Game.Playing)
                Open("Paused", Help, "Go on");
        }
        else if (button.Name is "Stylized" or "Low poly")
        {
            Style.Set(button.Name);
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
        Find("Volume icon").Icon = value == 0 ? "speaker-x" : value < 0.5f ? "speaker-low" : "speaker-high";
        Game.Volume = value;
        Audio.SetVolume("effects", value);
        Audio.SetVolume("interface", value);
    }
}
