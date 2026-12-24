using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;
using Keys = RealEngine.Input;

namespace UnityEngine;

public enum KeyCode
{
    None = 0, Backspace = 8, Tab = 9, Return = 13, Escape = 27, Space = 32,
    Comma = 44, Minus = 45, Period = 46, Slash = 47,
    Alpha0 = 48, Alpha1, Alpha2, Alpha3, Alpha4, Alpha5, Alpha6, Alpha7, Alpha8, Alpha9,
    Equals = 61,
    A = 97, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Delete = 127,
    UpArrow = 273, DownArrow, RightArrow, LeftArrow, Insert, Home, End, PageUp, PageDown,
    F1 = 282, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    RightShift = 303, LeftShift, RightControl, LeftControl, RightAlt, LeftAlt,
    Mouse0 = 323, Mouse1, Mouse2,
    JoystickButton0 = 330, JoystickButton1, JoystickButton2, JoystickButton3, JoystickButton4,
    JoystickButton5, JoystickButton6, JoystickButton7, JoystickButton8, JoystickButton9,

    [Obsolete("The engine does not know this key. Use another one.", true)] KeypadEnter = 271,
    [Obsolete("The engine does not know this key. Use another one.", true)] Keypad0 = 256,
    [Obsolete("The engine does not know this key. Use another one.", true)] Keypad1, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad2, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad3,
    [Obsolete("The engine does not know this key. Use another one.", true)] Keypad4, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad5, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad6,
    [Obsolete("The engine does not know this key. Use another one.", true)] Keypad7, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad8, [Obsolete("The engine does not know this key. Use another one.", true)] Keypad9,
    [Obsolete("The engine does not know this key. Use another one.", true)] CapsLock = 301,
    [Obsolete("The engine does not know this key. Use another one.", true)] BackQuote = 96,
    [Obsolete("The engine does not know this key. Use another one.", true)] Quote = 39,
    [Obsolete("The engine does not know this key. Use another one.", true)] Semicolon = 59,
    [Obsolete("The engine does not know this key. Use another one.", true)] LeftBracket = 91,
    [Obsolete("The engine does not know this key. Use another one.", true)] RightBracket = 93,
    [Obsolete("The engine does not know this key. Use another one.", true)] Backslash = 92,
    [Obsolete("The engine does not know this key. Use another one.", true)] LeftCommand = 310,
    [Obsolete("The engine does not know this key. Use another one.", true)] RightCommand = 309,

}

public enum CursorLockMode { None, Locked, Confined }
public enum TouchPhase { Began, Moved, Stationary, Ended, Canceled }

/// <summary>Keys, axes and the mouse, with the axes and buttons that a new Unity project has.</summary>
public static class Input
{
    // ------------------------------------------------------------------ keys

    static readonly Dictionary<KeyCode, string> named = new()
    {
        [KeyCode.Return] = "enter", [KeyCode.UpArrow] = "up", [KeyCode.DownArrow] = "down", [KeyCode.LeftArrow] = "left",
        [KeyCode.RightArrow] = "right", [KeyCode.PageUp] = "page up", [KeyCode.PageDown] = "page down", [KeyCode.LeftShift] = "shift",
        [KeyCode.RightShift] = "right shift", [KeyCode.LeftControl] = "ctrl", [KeyCode.RightControl] = "right ctrl",
        [KeyCode.LeftAlt] = "alt", [KeyCode.RightAlt] = "right alt", [KeyCode.Equals] = "equal",
    };
    static readonly string[] buttons = ["left", "right", "middle"];
    static readonly string[] pads = ["a", "b", "x", "y", "left bumper", "right bumper", "select", "start", "left stick", "right stick"];

    internal enum When { Held, Down, Up }

    static string NameOf(KeyCode key)
    {
        if (named.TryGetValue(key, out var name))
            return name;
        var text = key.ToString().ToLowerInvariant();
        return text.StartsWith("alpha") ? text[5..] : text;
    }

    static bool Is(KeyCode key, When when)
    {
        if (key == KeyCode.None)
            return false;
        if (key is >= KeyCode.Mouse0 and <= KeyCode.Mouse2)
            return Mouse(key - KeyCode.Mouse0, when);
        if (key is >= KeyCode.JoystickButton0 and <= KeyCode.JoystickButton9)
            return Pad(pads[key - KeyCode.JoystickButton0], when);
        return Key(NameOf(key), when);
    }
    static bool Key(string name, When when) => when switch
    {
        When.Held => Keys.Key(name),
        When.Down => Keys.KeyPressed(name),
        _ => Keys.KeyReleased(name),
    };
    static bool Mouse(int button, When when)
    {
        if (button < 0 || button >= buttons.Length)
            throw new ScriptException($"there is no mouse button {button}, only 0 for left, 1 for right and 2 for middle");
        return when switch
        {
            When.Held => Keys.Mouse(buttons[button]),
            When.Down => Keys.MousePressed(buttons[button]),
            _ => Keys.MouseReleased(buttons[button]),
        };
    }
    static bool Pad(string name, When when) => when switch
    {
        When.Held => Keys.Pad(name),
        When.Down => Keys.PadPressed(name),
        // The engine does not say when a button was let go, so it is remembered.
        _ => Host.Now.PadReleased(name),
    };
    internal static IEnumerable<string> PadsHeld() => pads.Where(Keys.Pad);

    public static bool GetKey(KeyCode key) => Is(key, When.Held);
    public static bool GetKeyDown(KeyCode key) => Is(key, When.Down);
    public static bool GetKeyUp(KeyCode key) => Is(key, When.Up);
    /// <summary>"space", "left shift", "w" and so on.</summary>
    public static bool GetKey(string name) => Is(KeyFrom(name), When.Held);
    public static bool GetKeyDown(string name) => Is(KeyFrom(name), When.Down);
    public static bool GetKeyUp(string name) => Is(KeyFrom(name), When.Up);

    static KeyCode KeyFrom(string name)
    {
        var plain = name.Trim().ToLowerInvariant();
        plain = plain switch
        {
            "left ctrl" => "leftcontrol", "right ctrl" => "rightcontrol", "enter" => "return",
            "up" or "down" or "left" or "right" => plain + "arrow",
            "=" => "equals", "-" => "minus", "," => "comma", "." => "period", "/" => "slash",
            "mouse 0" => "mouse0", "mouse 1" => "mouse1", "mouse 2" => "mouse2",
            _ when plain.Length == 1 && char.IsDigit(plain[0]) => "alpha" + plain,
            _ => plain.Replace(" ", ""),
        };
        return Enum.TryParse<KeyCode>(plain, true, out var key) && Enum.IsDefined(key) && !char.IsDigit(plain[0])
            ? key : throw new ScriptException($"there is no key named `{name}`");
    }

    public static bool anyKey => Any(When.Held);
    public static bool anyKeyDown => Any(When.Down);
    static readonly KeyCode[] simple = typeof(KeyCode).GetFields().Where(field =>
            field.IsLiteral && !field.IsDefined(typeof(ObsoleteAttribute), false)).Select(field => (KeyCode)field.GetValue(null))
        .Where(key => key != KeyCode.None).ToArray();
    static bool Any(When when) => simple.Any(key => Is(key, when));

    // ----------------------------------------------------------------- mouse

    public static bool GetMouseButton(int button) => Mouse(button, When.Held);
    public static bool GetMouseButtonDown(int button) => Mouse(button, When.Down);
    public static bool GetMouseButtonUp(int button) => Mouse(button, When.Up);

    /// <summary>In pixels from the bottom left, as Unity counts.</summary>
    public static Vector3 mousePosition => Keys.Cursor() is var at ? new Vector3(at.X, RealEngine.Camera.Pixels().Y - at.Y, 0) : default;
    public static Vector2 mouseScrollDelta => new(0, Keys.Scroll().Y);
    public static bool mousePresent => !Keys.Touch();

    // --------------------------------------------------------- axes, buttons

    const string Names = "Horizontal, Vertical, Mouse X, Mouse Y, Mouse ScrollWheel, Jump, Fire1, Fire2, Fire3, Submit and Cancel";

    /// <summary>-1 to 1. Keys go there within a third of a second.</summary>
    public static float GetAxis(string name) => name switch
    {
        "Horizontal" => Stick("left x") is not 0 and var stick ? stick : Host.Now.Axes.x,
        "Vertical" => Stick("left y") is not 0 and var stick ? stick : Host.Now.Axes.y,
        _ => GetAxisRaw(name),
    };

    /// <summary>-1, 0 or 1 from keys, without delay.</summary>
    public static float GetAxisRaw(string name) => name switch
    {
        "Horizontal" => Stick("left x") is not 0 and var stick ? stick : FromKeys().x,
        "Vertical" => Stick("left y") is not 0 and var stick ? stick : FromKeys().y,
        // What Unity's usual sensitivity of 0.1 makes of half a pixel.
        "Mouse X" => Keys.MouseMoved().X * 0.05f,
        "Mouse Y" => Keys.MouseMoved().Y * -0.05f,
        "Mouse ScrollWheel" => Keys.Scroll().Y * 0.1f,
        _ => GetButton(name) ? 1 : 0,
    };

    static float Stick(string axis) => Keys.PadAxis(axis) is var value && MathF.Abs(value) > 0.19f ? value : 0;
    internal static Vector2 FromKeys() => new(
        Mathf.Clamp(Keys.Axis("a", "d") + Keys.Axis("left", "right"), -1, 1),
        Mathf.Clamp(Keys.Axis("s", "w") + Keys.Axis("down", "up"), -1, 1));

    public static bool GetButton(string name) => Button(name, When.Held);
    public static bool GetButtonDown(string name) => Button(name, When.Down);
    public static bool GetButtonUp(string name) => Button(name, When.Up);

    static bool Button(string name, When when) => name switch
    {
        "Jump" => Key("space", when) || Pad("a", when),
        "Fire1" => Mouse(0, when) || Key("ctrl", when) || Pad("x", when),
        "Fire2" => Mouse(1, when) || Key("alt", when) || Pad("b", when),
        "Fire3" => Mouse(2, when) || Key("shift", when) || Pad("y", when),
        "Submit" => Key("enter", when) || Key("space", when) || Pad("a", when),
        "Cancel" => Key("escape", when) || Pad("b", when),
        "Horizontal" => Key("a", when) || Key("d", when) || Key("left", when) || Key("right", when),
        "Vertical" => Key("w", when) || Key("s", when) || Key("up", when) || Key("down", when),
        _ => throw new ScriptException($"there is no axis or button named `{name}`. This engine has no Input Manager: use {Names}, or ask for a key with Input.GetKey(KeyCode.E)"),
    };

    /// <summary>A new game starts without anything pressed.</summary>
    public static void ResetInputAxes() => Host.Now.Axes = default;
    public static string[] GetJoystickNames() => [];

    const string Fingers = "The first finger counts as the mouse: use Input.GetMouseButton(0) and Input.mousePosition. For looking around with others, use RealEngine.Input.Dragged().";
    [Obsolete(Fingers, true)] public static int touchCount => 0;
    [Obsolete(Fingers, true)] public static Touch[] touches => null;
    [Obsolete(Fingers, true)] public static Touch GetTouch(int index) => default;
    public static bool touchSupported => Keys.Touch();
    [Obsolete("The engine does not know how a phone is held.", true)] public static Vector3 acceleration => default;
    [Obsolete("Use a field of the interface (UiField), and its text.", true)] public static string inputString => "";
}

public struct Touch { public int fingerId; public Vector2 position, deltaPosition; public TouchPhase phase; }

public static class Cursor
{
    static CursorLockMode mode;
    /// <summary>Locked hides the mouse and keeps it in the window.</summary>
    public static CursorLockMode lockState
    {
        get => mode;
        set => Keys.LockMouse((mode = value) == CursorLockMode.Locked);
    }
    /// <summary>The engine hides the mouse only while it is locked, so this alone changes nothing.</summary>
    public static bool visible { get => mode != CursorLockMode.Locked; set { } }
    [Obsolete("The mouse cannot have an image. Hide it with Cursor.lockState and move an element of the interface.", true)]
    public static void SetCursor(Texture2D texture, Vector2 hotspot, int mode) { }
}
