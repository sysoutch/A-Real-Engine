// Lets the player choose a car before driving, and again whenever they like.
// Belongs to the object "Garage" of the interface. Its buttons are named like the
// kinds of cars below, "Color 1" and so on. The engine builds each car from the
// numbers of its component "Car", so there is no model to load.
public class Garage : Script
{
    public string key = "c"; // opens the choice again
    public float size = 1; // of the cars in the world
    public bool twoD = false; // seen from above in a 2D game
    public string kind = "Kart"; // what is chosen first
    public int color = 1;

    // Sizes in meters. The eyes are where the camera is in first person, above the
    // ground and ahead of the middle: over the steering wheel of a kart, and over
    // the hood of the others.
    record Kind(Vector Size, Vector Eyes, Physics Physics)
    {
        public string Name { get; init; } // if the engine calls it something else than the button
        public string Stripes { get; init; } = "None";
        public bool Open { get; init; }
        public bool Spoiler { get; init; }
        public bool Rack { get; init; }
    }

    // The fields of the component "CarPhysics", which are explained in the editor.
    record Physics(float Speed, float Acceleration, float Grip)
    {
        public float Stiffness { get; init; } = 1.5f;
        public float Travel { get; init; } = 0.14f;
        public float Lean { get; init; } = 0.35f;
        public float Drift { get; init; } = 0.4f;
        public string Driven { get; init; } = "Back";
    }

    static readonly Dictionary<string, Kind> Kinds = new()
    {
        ["Kart"] = new(new(1.35f, 1.05f, 2), new(0, 1.07f, -0.25f),
            new(19, 11, 2) { Stiffness = 2.6f, Travel = 0.09f, Lean = 0.12f })
            { Open = true, Stripes = "One", Spoiler = true },
        ["Small"] = new(new(1.65f, 1.48f, 3.4f), new(0, 1.25f, 0.95f),
            new(18, 9, 1.7f) { Driven = "Front" })
            { Rack = true },
        ["Sports"] = new(new(1.92f, 1.2f, 4.3f), new(0, 1.12f, 0.6f),
            new(25, 13, 1.95f) { Stiffness = 2.2f, Travel = 0.1f, Lean = 0.2f })
            { Stripes = "Two", Spoiler = true },
        ["Off-road"] = new(new(1.85f, 1.9f, 3.9f), new(0, 1.55f, 0.95f),
            new(17, 12, 1.6f) { Travel = 0.24f, Stiffness = 1.2f, Lean = 0.4f, Driven = "All" })
            { Name = "OffRoad", Rack = true },
        ["Pickup"] = new(new(1.95f, 1.8f, 5), new(0, 1.45f, 1.5f),
            new(20, 8, 1.45f) { Travel = 0.18f, Stiffness = 1.3f, Drift = 0.3f }),
        ["Van"] = new(new(1.9f, 2.15f, 4.6f), new(0, 1.6f, 2),
            new(16, 6, 1.45f) { Travel = 0.16f, Stiffness = 1.2f, Lean = 0.5f, Driven = "Front" }),
    };

    // As a color picker shows them: red, green and blue.
    static readonly Vector[] Colors =
    {
        new(208, 42, 30), new(240, 122, 24), new(244, 194, 28), new(74, 148, 66),
        new(25, 163, 163), new(36, 83, 180), new(232, 112, 156), new(36, 40, 46),
    };
    static readonly Vector Pale = new(240, 236, 226), Dark = new(36, 40, 46);
    const int Yellow = 3; // the color that needs dark stripes

    // How the kind that is chosen differs from the other buttons.
    static readonly object Chosen =
        new { raised = Light(new(46, 78, 140)), line = Light(new(120, 170, 255)), border = 3 };

    Entity player, car, driver, camera;
    View view; // the camera script that rests meanwhile
    float height; // of the picture, in a 2D game
    float angle = 215, screen, covered;
    bool choosing;
    int fresh; // frames until the panel is there and Enter means Drive

    // Components store light, which is not what a color picker shows.
    static Vector Light(Vector color)
    {
        static float Part(float value) => MathF.Pow(value / 255, 2.2f);
        return new(Part(color.X), Part(color.Y), Part(color.Z));
    }

    public override void Start()
    {
        player = Find("Player");
        car = Find("Car");
        driver = Find("Driver");
        camera = Find("Camera");
        if (twoD)
            height = camera.GetComponent("Camera")["projection"]["height"].Number;
        Find(kind).On = true;
        Find($"Color {color}").On = true;
        Build();
        Open(true);
        ShowDriver();
    }

    // Between choosing and driving.
    void Open(bool on)
    {
        choosing = on;
        Find("Choice").Visible = on;
        Find("Change car").Visible = !on;
        Find("Interface").Visible = !on;
        player.Script<Kart>().active = !on;
        if (on)
        {
            view = camera.Scripts<View>().FirstOrDefault(view => view.active);
            fresh = 3;
        }
        else
            Ui.Focus();
        if (view != null)
            view.active = !on;
        if (twoD)
        {
            // Closer while choosing.
            height *= on ? 0.5f : 2;
            camera.SetComponent("Camera", new { projection = new { height } });
        }
    }

    // Makes the car that is chosen.
    void Build()
    {
        var chosen = Kinds[kind];
        car.SetComponent("Car", new
        {
            kind = chosen.Name ?? kind,
            width = chosen.Size.X,
            height = chosen.Size.Y,
            length = chosen.Size.Z,
            color = Light(Colors[color - 1]),
            accent = Light(color == Yellow ? Dark : Pale),
            stripes = chosen.Stripes,
            spoiler = chosen.Spoiler,
            rack = chosen.Rack,
        });

        // What it bumps into things with is as long and wide as the car.
        var length = chosen.Size.Z * size;
        var high = player.GetComponent("Collider")["shape"]["size"].Vector.Y;
        var box = twoD ? new Vector(chosen.Size.X * size, length, 1) : new Vector(chosen.Size.X, high, length);
        player.SetComponent("Collider", new { shape = new { size = box } });

        // A 2D track is smaller, so everything on it is slower.
        var physics = chosen.Physics;
        player.SetComponent("CarPhysics", new
        {
            top_speed = physics.Speed * (twoD ? 0.56f : 1),
            acceleration = physics.Acceleration * (twoD ? 0.56f : 1),
            grip = physics.Grip * (twoD ? 0.8f : 1),
            steering = 34,
            stiffness = physics.Stiffness,
            travel = physics.Travel,
            lean = physics.Lean,
            drift = physics.Drift,
            driven = physics.Driven,
        });
        foreach (var each in camera.Scripts<View>())
            each.Fit(chosen.Eyes + Vector.Up * car.Position.Y, chosen.Size.Z);

        // The bars go from the slowest to the fastest car.
        Find("Speed bar").Value = (physics.Speed - 12) / (25 - 12);
        Find("Acceleration bar").Value = (physics.Acceleration - 3) / (13 - 3);
        Find("Grip bar").Value = (physics.Grip - 1.1f) / (2 - 1.1f);
        foreach (var name in Kinds.Keys)
        {
            var button = Find(name);
            button.RemoveComponent("UiTheme");
            if (name == kind)
                button.SetComponent("UiTheme", Chosen);
        }
        for (var index = 1; index <= Colors.Length; index++)
            Find($"Color {index}").Icon = index == color ? "check" : "";
    }

    // One row of buttons on a wide screen, two on a narrow one.
    void Arrange()
    {
        var now = Ui.Size();
        if (screen == now.X)
            return;
        screen = now.X;
        var wide = screen >= 1240;
        var width = wide ? 1152 : 656;
        var columns = wide ? 6 : 3;
        static void Resize(string name, float x, float y) =>
            Find(name).SetComponent("UiElement", new { size = new Vector(x, y) });
        Resize("Kinds", width, 0);
        Resize("Rest", width, 0);
        foreach (var name in Kinds.Keys)
            Resize(name, (width - 10f * (columns - 1)) / columns, 76);
        for (var index = 1; index <= Colors.Length; index++)
            Resize($"Color {index}", wide ? 56 : 73, 56);
        Resize("Drive", wide ? 176 : 212, 62);
        covered = (wide ? 212 : 378) / now.Y;
    }

    public override void Update(float dt)
    {
        Arrange();
        if (!choosing)
        {
            if (Input.KeyPressed(key) || Input.PadPressed("x"))
                Open(true);
            ShowDriver();
            return;
        }
        fresh--;
        if (fresh == 0)
            Ui.Focus(Find("Drive"));
        // The panel covers the lower part of the picture, so the car is above the middle.
        var place = player.Position;
        if (twoD)
        {
            camera.Position = new Vector(place.X, place.Y - height * covered * 0.5f, camera.Position.Z);
            return;
        }
        // Goes around the car, or where a finger or the mouse drags it.
        var dragged = Input.Dragged().X;
        if (Input.Mouse("left") && !Ui.Hovered())
            dragged += Input.MouseMoved().X;
        angle += dt * 14 - dragged * 0.4f;
        var turn = angle * MathF.PI / 180;
        var chosen = Kinds[kind].Size;
        var away = (2.4f + chosen.Z * 0.55f) / (1 - covered);
        if (Ui.Size().X < Ui.Size().Y)
            away *= 1.55f;
        camera.Position = place + new Vector(MathF.Sin(turn) * away, 1.1f + chosen.Y * 0.5f, MathF.Cos(turn) * away);
        camera.LookAt(place - Vector.Up * away * covered * 0.5f);
    }

    // Karts are open. Through the driver's eyes, the driver would be in the way.
    void ShowDriver()
    {
        var inside = camera.Scripts<View>().Any(view => view.active && view.Inside);
        driver.Active = Kinds[kind].Open && (choosing || !inside);
    }

    public override void OnToggle(Entity button, bool on)
    {
        if (!on)
            return;
        if (Kinds.ContainsKey(button.Name))
            kind = button.Name;
        else
            color = int.Parse(button.Name.Replace("Color ", ""));
        Build();
        ShowDriver();
    }

    public override void OnClick(Entity button)
    {
        if (button.Name == "Drive")
            Open(false);
        else if (button.Name == "Change car")
            Open(true);
    }
}
