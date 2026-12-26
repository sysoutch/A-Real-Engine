// What the player wants, from the keyboard, the mouse, a gamepad, or the buttons
// on a touch screen. Touch.cs says which of those buttons are there and held.
public static class Controls
{
    static readonly Dictionary<string, bool> held = new();
    static readonly HashSet<string> tapped = new();

    // Null for a button that is hidden.
    public static void SetButton(string name, bool? isHeld)
    {
        if (isHeld == true && !Held(name))
            tapped.Add(name);
        else
            tapped.Remove(name);
        if (isHeld is bool now)
            held[name] = now;
        else
            held.Remove(name);
    }

    static bool Shown(string button) => held.ContainsKey(button);

    static bool Held(string button) => held.GetValueOrDefault(button);

    // True in the frame in which a finger came down on it.
    static bool Tapped(string button) => tapped.Contains(button);

    // From -1 to 1: what a stick says, and the keys or buttons for more and less.
    static float Axis(float stick, bool more, bool less) =>
        Math.Clamp(stick + (more ? 1 : 0) - (less ? 1 : 0), -1, 1);

    static bool Key(string name, string other) => Input.Key(name) || Input.Key(other);

    // X is right, Y is up or forward. The length is at most 1.
    public static Vector Move()
    {
        var way = Input.Direction();
        var x = way.X + (Held("Right") ? 1 : 0) - (Held("Left") ? 1 : 0);
        var y = way.Y + (Held("Up") ? 1 : 0) - (Held("Down") ? 1 : 0);
        return new Vector(x, y, 0).Limited(1);
    }

    // True in the frame in which the player asks for a jump.
    public static bool Jump() => Input.KeyPressed("space") || Input.PadPressed("a") || Tapped("Jump");

    // True while the player wants to go down in the water.
    public static bool Dive() => Input.Key("c") || Input.Pad("left bumper") || Held("Dive");

    // For cars: throttle and steering from -1 to 1, and whether the handbrake is on.
    // Unlike when walking, both can be all the way at once.
    public static (float Throttle, float Steer, bool Handbrake) Drive()
    {
        var gas = Axis(0, Input.Pad("right trigger"), Input.Pad("left trigger"));
        var wheel = Input.PadAxis("left x");
        var throttle = Axis(Axis(gas, Key("w", "up"), Key("s", "down")), Held("Up"), Held("Down"));
        return (
            throttle == 0 ? Input.PadAxis("left y") : throttle,
            Axis(Axis(wheel, Key("d", "right"), Key("a", "left")), Held("Right"), Held("Left")),
            Input.Key("space") || Input.Pad("a") || Held("Handbrake"));
    }

    // For planes: pitch, 1 is nose up, roll and yaw, 1 is right, all from -1 to 1. The
    // throttle says whether the player wants more, 1, or less, -1.
    public static (float Pitch, float Roll, float Yaw, float Throttle, bool Brake) Fly() => (
        Axis(Input.PadAxis("left y"), Input.Key("up") || Held("Up"), Input.Key("down") || Held("Down")),
        Axis(Input.PadAxis("left x"), Key("d", "right") || Held("Right"), Key("a", "left") || Held("Left")),
        Axis(0, Input.Key("e") || Input.Pad("right bumper"), Input.Key("q") || Input.Pad("left bumper")),
        Axis(
            0,
            Input.Key("w") || Input.Pad("right trigger") || Held("Faster"),
            Input.Key("s") || Input.Pad("left trigger") || Held("Slower")),
        Input.Key("space") || Input.Pad("a"));

    // True in the frame in which the player wants another plane.
    public static bool ChangePlane(string key) =>
        Input.KeyPressed(key) || Input.PadPressed("x") || Tapped("Plane");

    // True in the frame in which the player wants on an animal, or off again.
    public static bool Ride() => Input.KeyPressed("e") || Input.PadPressed("x") || Tapped("Ride");

    // True in the frame in which the player wants to begin anew.
    public static bool Restart() => Input.KeyPressed("r") || Input.PadPressed("b");

    // How far the player turns the view, in pixels: with the mouse, or with a
    // finger that is dragged over the game.
    public static Vector Look() => Input.MouseMoved() + Input.Dragged() * 1.5f;

    // True in the frame in which the player wants to see the game another way.
    public static bool ChangeView(string key) =>
        Input.KeyPressed(key) || Input.PadPressed("y") || Tapped("View");

    // True in the frame in which the player puts a block, and in which they take
    // one away. With fingers there are buttons for both while a finger turns the
    // view. Otherwise a tap puts a block, or takes it while "Take" is held.
    public static (bool Put, bool Take) Build()
    {
        if (Shown("Build"))
            return (Tapped("Build"), Tapped("Take"));
        var tap = Input.MousePressed("left") && !Ui.Hovered();
        var take = Held("Take");
        return (tap && !take, Input.MousePressed("right") || (tap && take));
    }

    // True while the player shoots. A finger on the game counts, one on a button
    // does not. While a finger turns the view, there is a button for it.
    public static bool Fire()
    {
        if (Shown("Shoot"))
            return Held("Shoot");
        return (Input.Mouse("left") && !Ui.Hovered()) || Input.Pad("right trigger");
    }
}
