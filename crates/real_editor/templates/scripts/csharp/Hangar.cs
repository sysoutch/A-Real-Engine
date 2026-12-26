// Changes the plane while it stands on the ground. The engine builds each one from the
// numbers of its component "Airplane", so there is no model to load.
public class Hangar : Script
{
    public string key = "c";
    public bool twoD = false; // the plane is inside the player in a 2D game

    // Sizes in meters. `Physics` changes the component "PlanePhysics", whose fields are
    // explained in the editor. The eyes are where the camera is in first person:
    // over the nose. Colors are as a color picker shows them.
    record Kind(string Name, float Length, float Span, Vector Eyes, float Distance, object Physics)
    {
        public Vector Color { get; init; }
        public Vector Accent { get; init; }
        public string Stripes { get; init; } = "One";
        public string Sound { get; init; } = "propeller";
    }

    static readonly Kind[] Kinds =
    {
        new("Trainer", 7, 9.6f, new(0, 1.98f, -1.2f), 14,
            new { top_speed = 42, stall_speed = 13, acceleration = 9, roll = 2.4f, pitch = 1.5f })
            { Color = new(233, 231, 226), Accent = new(205, 56, 48) },
        new("Stunt", 6.4f, 7.4f, new(0, 1.95f, -0.5f), 13,
            new { top_speed = 58, stall_speed = 15, acceleration = 13, roll = 3.8f, pitch = 2 })
            { Color = new(249, 196, 48), Accent = new(48, 63, 101), Stripes = "Two" },
        new("Biplane", 6.2f, 7.8f, new(0, 2.36f, 0.25f), 13,
            new { top_speed = 35, stall_speed = 11, acceleration = 8, roll = 2.8f, pitch = 1.9f })
            { Color = new(210, 63, 48), Accent = new(238, 226, 198) },
        new("Jet", 10.5f, 7.6f, new(0, 2.2f, -4.1f), 19,
            new { top_speed = 90, stall_speed = 21, acceleration = 17, roll = 3.4f, pitch = 1.3f })
            { Color = new(161, 173, 184), Accent = new(70, 121, 178), Sound = "jet engine" },
    };

    int chosen;

    // Components keep colors as light.
    static Vector Light(Vector color)
    {
        static float Part(float value) => MathF.Pow(value / 255, 2.2f);
        return new(Part(color.X), Part(color.Y), Part(color.Z));
    }

    public override void Update(float dt)
    {
        if (!Controls.ChangePlane(key) || !Entity.Grounded || Entity.AirSpeed > 1)
            return;
        chosen = (chosen + 1) % Kinds.Length;
        Choose(Kinds[chosen]);
        Audio.Play("click");
    }

    void Choose(Kind kind)
    {
        var shown = twoD ? Find("Airplane") : Entity;
        shown.SetComponent("Airplane", new
        {
            kind = kind.Name,
            length = kind.Length,
            span = kind.Span,
            color = Light(kind.Color),
            accent = Light(kind.Accent),
            stripes = kind.Stripes,
        });
        Entity.SetComponent("PlanePhysics", kind.Physics);
        Entity.SetComponent("AudioSource", new { sound = kind.Sound });
        // It drops the last bit onto its wheels.
        var flies = Entity.Script<Plane>();
        Entity.Teleport(flies.Home + Vector.Up * 0.2f);
        Entity.Rotation = flies.Heading;
        foreach (var view in Find("Camera").Scripts<View>())
            view.Fit(kind.Eyes, kind.Distance);
    }
}
