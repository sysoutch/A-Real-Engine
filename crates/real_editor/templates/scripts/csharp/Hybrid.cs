// Changes how the whole world looks and where it is seen from, with keys, a gamepad or
// the buttons inside this object. The player always moves in the same 3D world: only
// what is seen differs. The groups inside "World" are switched on and off for it.
public class Hybrid : Script
{
    public string look = "3D"; // the names of the buttons in "Looks" and "Cameras"
    public string view = "Third person";
    public bool ascii3d = false; // whether worlds with depth are made of letters
    public bool ascii2d = false; // and flat ones
    public string lookKey = "l";
    public string viewKey = "v";
    public string asciiKey = "t";

    // Flat worlds have a camera without far and near, and pictures as bright as they are.
    // Those with pictures show them instead of models.
    record Look(string Name, string Style, bool Flat, bool Pictures, params string[] Groups);

    // An offset goes from the player to the camera.
    record Way(string Name, Vector? Offset = null, Vector? FlatOffset = null);

    static readonly Look[] Looks =
    {
        new("3D", "stylized", false, false, "World 3D", "Models"),
        new("Low poly", "low poly", false, false, "World 3D", "Models"),
        new("2D", "stylized", true, true),
        new("Pixel art", "pixel art", true, true),
        new("2D in 3D", "stylized", false, true, "World 3D", "Cutouts"),
        new("Pixel art in 3D", "pixel art", false, true, "World 3D", "Cutouts"),
    };

    static readonly Way[] Ways =
    {
        new("First person"),
        new("Third person"),
        new("Side", new Vector(0, 2.5f, 13), new Vector(0, 0, 20)),
        new("From above", new Vector(0, 16, 8), new Vector(0, 17.32f, 10)),
        new("Isometric", new Vector(-11, 13, 11)),
    };

    const float FlatSize = 14; // how many meters of a flat world fit on the screen, from top to bottom
    const float FlatAbove = 2.5f; // from the side, more of the sky than of the ground
    const string Always = "Crates"; // the group that is there in every look

    // Colors of the buttons, and of their icons.
    static readonly float[] On = { 1, 0.62f, 0.12f, 1 }, Off = { 1, 1, 1, 0.1f };
    static readonly float[] Ink = { 0.05f, 0.02f, 0, 1 }, Pale = { 1, 1, 1, 1 };

    static Look LookOf(string name) => Looks.FirstOrDefault(one => one.Name == name) ?? Looks[0];

    static Way WayOf(string name) => Ways.FirstOrDefault(one => one.Name == name) ?? Ways[0];

    // A flat world is only seen from the side and from above.
    static bool Fits(Way way, Look now) => !now.Flat || way.FlatOffset != null;

    Way ShownWay(Look now)
    {
        var way = WayOf(view);
        return Fits(way, now) ? way : WayOf("Side");
    }

    // Whether this world is made of letters: flat ones have a choice of their own.
    bool InLetters(Look now) => now.Flat ? ascii2d : ascii3d;

    void SetLetters(Look now, bool on)
    {
        if (now.Flat)
            ascii2d = on;
        else
            ascii3d = on;
    }

    public override void Start() => Show();

    public override void Update(float dt)
    {
        var now = LookOf(look);
        if (Input.KeyPressed(lookKey) || Input.PadPressed("x"))
        {
            look = Looks[(Array.IndexOf(Looks, now) + 1) % Looks.Length].Name;
            Show();
        }
        else if (Controls.ChangeView(viewKey))
        {
            var index = Array.IndexOf(Ways, ShownWay(now));
            do
                index = (index + 1) % Ways.Length;
            while (!Fits(Ways[index], now));
            view = Ways[index].Name;
            Show();
        }
        else if (Input.KeyPressed(asciiKey) || Input.PadPressed("b"))
        {
            SetLetters(now, !InLetters(now));
            Show();
        }
    }

    // One of the buttons was pressed.
    public override void OnToggle(Entity button, bool on)
    {
        if (button.Name == "ASCII")
            SetLetters(LookOf(look), on);
        else if (!on)
            return;
        else if (button.Parent.Name == "Looks")
            look = button.Name;
        else
            view = button.Name;
        Show();
    }

    void Show()
    {
        var now = LookOf(look);
        var way = ShownWay(now);
        Style.Set(now.Style);
        Style.SetAscii(InLetters(now));
        ShowWorld(now, way);
        ShowPlayer(now, way);
        ShowCamera(now, way);
        TurnPictures(way);
        ShowButtons(now, way);
    }

    static void ShowWorld(Look now, Way way)
    {
        var flat = way.Name == "Side" ? "Flat side" : "Flat above";
        var groups = now.Flat ? new[] { "Flat ground", flat } : now.Groups;
        foreach (var group in Find("World").Children)
            group.Active = group.Name == Always || groups.Contains(group.Name);
        foreach (var coin in FindAll("Coin"))
        {
            coin.Children[0].Active = !now.Pictures;
            coin.Children[1].Active = now.Pictures;
        }
    }

    static void ShowPlayer(Look now, Way way)
    {
        var player = Find("Player");
        var side = way.Name == "Side";
        var eyes = way.Name == "First person";
        foreach (var part in player.Children)
        {
            switch (part.Name)
            {
                case "Body":
                    part.Active = !now.Pictures;
                    break;
                case "Side picture":
                    part.Active = now.Pictures && side;
                    part.SetComponent("Sprite", new { unlit = now.Flat });
                    break;
                case "Picture":
                    part.Active = now.Pictures && !side && !eyes;
                    part.SetComponent("Sprite", new { unlit = now.Flat });
                    break;
                case "Shadow":
                    part.Active = now.Flat && !side;
                    break;
            }
        }
        player.Script<Walk>().sideOnly = side;
        // The ground of another look may end earlier, and from the side there is one line only.
        var place = player.Position;
        var z = side ? 0 : Math.Clamp(place.Z, -5.5f, 4.8f);
        var x = Math.Clamp(place.X, -13.4f, 43.4f);
        if (x != place.X || z != place.Z)
            player.Teleport(new Vector(x, place.Y + 0.1f, z));
    }

    // The pictures look where the body did, as seen from the camera.
    static void TurnPictures(Way way)
    {
        var camera = Find("Camera");
        var turn = way.Name == "First person" ? camera.Script<FirstPerson>().turn : camera.Script<Orbit>().turn;
        turn *= MathF.PI / 180;
        var away = way.Offset ?? new Vector(MathF.Sin(turn), 0, MathF.Cos(turn));
        var ahead = new Vector(-away.X, 0, -away.Z).Normalized;
        var right = new Vector(-ahead.Z, 0, ahead.X);
        var player = Find("Player");
        var facing = player.Children[0].Forward;
        foreach (var part in player.Children)
            if (part.Name is "Picture" or "Side picture")
                part.PlayToward("idle", facing.Dot(right), facing.Dot(ahead));
    }

    static void ShowCamera(Look now, Way way)
    {
        var camera = Find("Camera");
        var follow = camera.Script<Follow>();
        camera.Script<FirstPerson>().active = way.Name == "First person";
        camera.Script<Orbit>().active = way.Name == "Third person";
        follow.active = way.Offset != null;
        if (now.Flat)
            camera.SetComponent("Camera", new { projection = new { type = "Orthographic", height = FlatSize }, sky = false });
        else
            camera.SetComponent("Camera", new { projection = "Perspective", sky = true });
        if ((now.Flat ? way.FlatOffset : way.Offset) is Vector offset)
        {
            follow.offset = offset;
            follow.height = now.Flat && way.Name == "Side" ? FlatAbove : 0;
            camera.Position = Find("Player").Position + offset + Vector.Up * follow.height;
            // A view that turns with the mouse catches it again by itself.
            Input.LockMouse(false);
        }
    }

    static void ShowButton(Entity button, bool on)
    {
        button.On = on;
        button.SetComponent("UiPanel", new { color = on ? On : Off });
        button.SetComponent("UiIcon", new { color = on ? Ink : Pale });
    }

    // It has an icon, its name, and for which worlds it is.
    static void ShowAscii(Entity button, bool on, string world)
    {
        button.On = on;
        button.SetComponent("UiPanel", new { color = on ? On : Off });
        var color = on ? Ink : Pale;
        button.Children[0].SetComponent("UiIcon", new { color });
        button.Children[1].SetComponent("UiText", new { color });
        button.Children[2].SetComponent("UiText", new { color, text = world });
    }

    void ShowButtons(Look now, Way way)
    {
        var ascii = InLetters(now);
        foreach (var row in Entity.Children)
        {
            if (row.Name == "Looks")
            {
                foreach (var button in row.Children)
                    ShowButton(button, button.Name == now.Name);
            }
            else if (row.Name == "Cameras")
            {
                foreach (var button in row.Children)
                {
                    ShowButton(button, button.Name == way.Name);
                    button.Visible = Fits(WayOf(button.Name), now);
                }
            }
            else if (row.Name == "ASCII")
            {
                ShowAscii(row, ascii, now.Flat ? "in 2D" : "in 3D");
            }
            else if (row.Name == "Chosen")
            {
                row.Text = $"{now.Name}{(ascii ? ", ASCII" : "")}, {way.Name}";
            }
        }
    }
}
