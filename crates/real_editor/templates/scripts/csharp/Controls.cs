// What the player wants, from the keyboard, the mouse or a gamepad.
public static class Controls
{
    // From -1 to 1: what a stick says, and the keys or buttons for more and less.
    static float Axis(float stick, bool more, bool less) =>
        Math.Clamp(stick + (more ? 1 : 0) - (less ? 1 : 0), -1, 1);

    static bool Key(string name, string other) => Input.Key(name) || Input.Key(other);

    // X is right, Y is up or forward. The length is at most 1.
    public static Vector Move() => Input.Direction();

    // True in the frame in which the player asks for a jump.
    public static bool Jump() => Input.KeyPressed("space") || Input.PadPressed("a");

    // For cars: throttle and steering from -1 to 1, and whether the handbrake is on.
    // Unlike when walking, both can be all the way at once.
    public static (float Throttle, float Steer, bool Handbrake) Drive()
    {
        var gas = Axis(0, Input.Pad("right trigger"), Input.Pad("left trigger"));
        var throttle = Axis(gas, Key("w", "up"), Key("s", "down"));
        return (
            throttle == 0 ? Input.PadAxis("left y") : throttle,
            Axis(Input.PadAxis("left x"), Key("d", "right"), Key("a", "left")),
            Input.Key("space") || Input.Pad("a"));
    }

    // For planes: pitch, 1 is nose up, roll and yaw, 1 is right, all from -1 to 1. The
    // throttle says whether the player wants more, 1, or less, -1.
    public static (float Pitch, float Roll, float Yaw, float Throttle, bool Brake) Fly() => (
        Axis(Input.PadAxis("left y"), Input.Key("up"), Input.Key("down")),
        Axis(Input.PadAxis("left x"), Key("d", "right"), Key("a", "left")),
        Axis(0, Input.Key("e") || Input.Pad("right bumper"), Input.Key("q") || Input.Pad("left bumper")),
        Axis(0, Input.Key("w") || Input.Pad("right trigger"), Input.Key("s") || Input.Pad("left trigger")),
        Input.Key("space") || Input.Pad("a"));

    // True in the frame in which the player wants another plane.
    public static bool ChangePlane(string key) => Input.KeyPressed(key) || Input.PadPressed("x");

    // True in the frame in which the player wants to begin anew.
    public static bool Restart() => Input.KeyPressed("r") || Input.PadPressed("b");

    // How far the player turns the view, in pixels: with the mouse, or with a
    // finger that is dragged over the game.
    public static Vector Look() => Input.MouseMoved() + Input.Dragged() * 1.5f;

    // True in the frame in which the player wants to see the game another way.
    public static bool ChangeView(string key) => Input.KeyPressed(key) || Input.PadPressed("y");

    // True in the frame in which the player puts a block, and in which they take
    // one away. A click on a button of the interface does neither.
    public static (bool Put, bool Take) Build() =>
        (Input.MousePressed("left") && !Ui.Hovered(), Input.MousePressed("right"));

    // True while the player shoots.
    public static bool Fire() =>
        (Input.Mouse("left") && !Ui.Hovered()) || Input.Pad("right trigger");
}
