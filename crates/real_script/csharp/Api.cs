// Every function of the engine, with types. The names in quotes are those of
// `ScriptApi`. A test checks that none is missing.
using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine.Internal;

namespace RealEngine;

/// <summary>What the camera sees at one place on the screen.</summary>
public readonly record struct Ray(Vector Origin, Vector Direction);

/// <summary>The first thing in a direction.</summary>
public sealed record RayHit(Entity Object, Vector Point, Vector Normal, float Distance)
{
    /// <summary>The part of the object that was hit, or the object itself. Known after <see cref="Physics.RaycastAll"/> and <see cref="Physics.Sweep(float, Vector, Vector, float?, uint?, bool, Entity)"/>.</summary>
    public Entity Collider { get; init; } = Object;
}

/// <summary>Can be used without its name: <c>Find("Player")</c>.</summary>
public static class Engine
{
    /// <summary>The object with this name, or null.</summary>
    public static Entity Find(string name) => Host.Function("find", name).Entity;
    /// <summary>All objects with this name.</summary>
    public static Entity[] FindAll(string name) => Entities(Host.Function("find_all", name));
    /// <summary>All objects that have a component, such as "Camera".</summary>
    public static Entity[] FindWith(string component) => Entities(Host.Function("find_with", component));
    /// <summary>"windows", "macos", "linux", "android", "ios" or "web".</summary>
    public static string Platform() => Host.Function("platform").Text;
    /// <summary>Ends the game.</summary>
    public static void Quit() => Host.Function("quit");
    /// <summary>Ends the game and starts it again, for settings that only count from the start on. In a browser the page loads anew. Does nothing in the editor.</summary>
    public static void Restart() => Host.Function("restart");

    /// <summary>Adds an object from a prefab or model.</summary>
    public static Entity Spawn(string prefab, Vector? position = null, Vector? rotation = null) =>
        Host.Function("spawn", prefab, position, rotation).Entity;

    /// <summary>Adds an object from components: <c>Spawn(new { name = "Box", MeshRenderer = new { } })</c>.</summary>
    public static Entity Spawn(object components, Vector? position = null, Vector? rotation = null) =>
        Host.Function("spawn", Data.Of(components), position, rotation).Entity;

    /// <summary>Shows values in the console.</summary>
    public static void Print(params object[] values) => Host.Log(string.Join("  ", values.Select(Show)));

    /// <summary>Calls a function that a game added to the engine's script functions.</summary>
    public static Data Call(string function, params object[] values) =>
        Host.Function(function, values.Select(Data.Of).ToArray());

    static object Show(object value) => value ?? "null";

    internal static Entity[] Entities(Data list) => list.List.Select(item => item.Entity).ToArray();

    internal static Data Options(params ReadOnlySpan<(string, Data)> options)
    {
        var map = new Dictionary<string, Data>();
        foreach (var (name, value) in options)
            if (!value.IsNil)
                map[name] = value;
        return map;
    }
}

public static class Input
{
    /// <summary>Where the player wants to go, from WASD, the arrow keys or the left stick. X is right, Y is up, and the length is at most 1.</summary>
    public static Vector Direction() => Host.Function("input.direction").Vector;
    /// <summary>Whether a key is held down, such as "a", "space" or "left".</summary>
    public static bool Key(string name) => Host.Function("input.key", name).Bool;
    public static bool KeyPressed(string name) => Host.Function("input.key_pressed", name).Bool;
    public static bool KeyReleased(string name) => Host.Function("input.key_released", name).Bool;
    /// <summary>-1, 0 or 1 from two keys.</summary>
    public static float Axis(string negative, string positive) => Host.Function("input.axis", negative, positive).Number;
    /// <summary>Whether "left", "right" or "middle" is held down.</summary>
    public static bool Mouse(string button) => Host.Function("input.mouse", button).Bool;
    public static bool MousePressed(string button) => Host.Function("input.mouse_pressed", button).Bool;
    public static bool MouseReleased(string button) => Host.Function("input.mouse_released", button).Bool;
    /// <summary>How far the mouse moved since the last frame.</summary>
    public static Vector MouseMoved() => Host.Function("input.mouse_moved").Vector;
    /// <summary>How far a finger was dragged over the game since the last frame, for looking around. The picture counts as 720 high, or as 720 wide if it is higher than wide. Fingers on a button do not count.</summary>
    public static Vector Dragged() => Host.Function("input.dragged").Vector;
    /// <summary>The mouse position in pixels from the top left.</summary>
    public static Vector Cursor() => Host.Function("input.cursor").Vector;
    /// <summary>How far the mouse wheel turned since the last frame.</summary>
    public static Vector Scroll() => Scrolled(Host.Function("input.scroll"));
    /// <summary>Hides the mouse and keeps it in the window, for looking around.</summary>
    public static void LockMouse(bool locked) => Host.Function("input.lock_mouse", locked);
    /// <summary>Whether the game holds the mouse now. In a browser Escape takes it away without a key press, and so does another window: a good moment for a pause menu.</summary>
    public static bool MouseLocked() => Host.Function("input.mouse_locked").Bool;
    /// <summary>Whether false jumps of the mouse are left out, which browsers report now and then. On, unless the project's settings say otherwise.</summary>
    public static void FixMouseJumps(bool on) => Host.Function("input.fix_mouse_jumps", on);
    /// <summary>Whether the player uses fingers: on a phone or tablet, or after touching the screen. For hints that name the right controls.</summary>
    public static bool Touch() => Host.Function("input.touch").Bool;
    /// <summary>Whether a gamepad button is held down, such as "a", "start" or "left trigger".</summary>
    public static bool Pad(string button) => Host.Function("input.pad", button).Bool;
    public static bool PadPressed(string button) => Host.Function("input.pad_pressed", button).Bool;
    /// <summary>-1 to 1 for "left x", "left y", "right x" or "right y".</summary>
    public static float PadAxis(string axis) => Host.Function("input.pad_axis", axis).Number;

    static Vector Scrolled(Data data) => data.Kind == Data.Kinds.Number ? new Vector(0, data.Number) : data.Vector;
}

/// <summary>An action of the game, such as "Jump" of the map "Player".</summary>
public sealed record ActionInfo(string Name, string Map, string Path, string About, string Kind);
/// <summary>A key, a button or one part of several that belong to an action. <paramref name="Text"/> is for the screen.</summary>
public sealed record ActionControl(string Control, string Text, string Part, string[] Schemes, bool Changed);
/// <summary>How the choice of a new key ended: "bound", "refused", "canceled" or "timed out".</summary>
public sealed record Rebound(string Action, string Result, string Control, string Text, string[] Conflicts);
/// <summary>How strongly movements of an action count, normally 1.</summary>
public readonly record struct Sensitivity(float Amount, bool InvertX, bool InvertY);
/// <summary>A keyboard, a mouse, a gamepad or something else that is connected.</summary>
public sealed record InputDevice(int Id, string Kind, string Name);

/// <summary>
/// What players want, whichever key, button or finger that is. The tab Input of the
/// editor says which actions there are. Players count from 1.
/// </summary>
public static class Actions
{
    /// <summary>Whether the player just began to use an action, such as "Jump". For one that has to be held or tapped, it is the moment when that is done.</summary>
    public static bool Pressed(string action, int player = 1) => Host.Function("actions.pressed", action, player).Bool;
    /// <summary>Whether the player uses an action now, such as "Sprint".</summary>
    public static bool Held(string action, int player = 1) => Host.Function("actions.held", action, player).Bool;
    /// <summary>Whether the player just stopped using an action.</summary>
    public static bool Released(string action, int player = 1) => Host.Function("actions.released", action, player).Bool;
    /// <summary>Whether an action did what it is for: a button was pressed, held long enough or tapped, or a value changed.</summary>
    public static bool Performed(string action, int player = 1) => Host.Function("actions.performed", action, player).Bool;
    /// <summary>How far an action is used, as a number: 0 or 1 for a button, and between them for a trigger.</summary>
    public static float Value(string action, int player = 1) => Host.Function("actions.value", action, player).Number;
    /// <summary>The direction of an action, such as "Move": X is right and Y is up or forward, at most 1 long. For "Look" it is how far to turn for this frame.</summary>
    public static Vector Vector(string action, int player = 1) => Host.Function("actions.vector", action, player).Vector;
    /// <summary>The same as <see cref="Value"/>, one picture earlier.</summary>
    public static float LastValue(string action, int player = 1) => Host.Function("actions.last_value", action, player).Number;
    /// <summary>The same as <see cref="Vector"/>, one picture earlier.</summary>
    public static Vector LastVector(string action, int player = 1) => Host.Function("actions.last_vector", action, player).Vector;
    /// <summary>What to write on the screen for an action, for the devices that the player uses now: "Space", "A" or "W A S D".</summary>
    public static string Prompt(string action, int player = 1) => Host.Function("actions.prompt", action, player).Text;
    /// <summary>All actions, or those of one map, for a settings menu.</summary>
    public static ActionInfo[] List(string map = null) =>
        Host.Function("actions.list", map).List.Select(one => new ActionInfo(one["name"].Text, one["map"].Text, one["path"].Text, one["about"].Text, one["kind"].Text)).ToArray();
    /// <summary>Whether actions work at all. Turned off, everything that was held is let go.</summary>
    public static void SetEnabled(bool on) => Host.Function("actions.set_enabled", on);
    /// <summary>Moves a control as if a device had done it, such as "touch/jump". The value is a number, true or false, or a direction, and stays until the next one.</summary>
    public static void Report(string control, Data value) => Host.Function("actions.report", control, value);

    /// <summary>Turns a map of actions on, such as "Player", for one player or for all.</summary>
    public static void Enable(string map, int? player = null) => Host.Function("actions.enable", map, player);
    /// <summary>Turns a map of actions off. What was held in it is let go.</summary>
    public static void Disable(string map, int? player = null) => Host.Function("actions.disable", map, player);
    /// <summary>Turns a map on and the others for the game off, such as from "Player" to "Vehicle".</summary>
    public static void SwitchTo(string map, int? player = null) => Host.Function("actions.switch_to", map, player);
    /// <summary>Whether a map of actions is on.</summary>
    public static bool IsEnabled(string map, int player = 1) => Host.Function("actions.is_enabled", map, player).Bool;
    /// <summary>Turns a single action on or off.</summary>
    public static void EnableAction(string action, bool on, int player = 1) => Host.Function("actions.enable_action", action, on, player);

    /// <summary>Waits for the next key or button of the player and gives it to an action. How it ended is in <see cref="Rebound"/>, and scripts hear <see cref="Script.OnInput"/>. <paramref name="part"/> is one of several keys, such as "up" of "Move". <paramref name="onConflict"/> is "warn", "refuse", "allow" or "swap".</summary>
    public static void Rebind(string action, string part = null, string scheme = null, int? player = null, string cancel = null, float? seconds = null, string onConflict = null) =>
        Host.Function("actions.rebind", action, Engine.Options(("part", part), ("scheme", scheme), ("player", player), ("cancel", cancel), ("seconds", seconds), ("on_conflict", onConflict)));
    /// <summary>Whether the game waits for a new key or button now.</summary>
    public static bool IsRebinding => Host.Function("actions.is_rebinding").Bool;
    /// <summary>Ends the waiting for a new key without a change.</summary>
    public static void StopRebinding() => Host.Function("actions.stop_rebinding");
    /// <summary>How the choice of a new key ended, in the frame in which it did, else null.</summary>
    public static Rebound Rebound()
    {
        var one = Host.Function("actions.rebound");
        return one.IsNil ? null : new Rebound(one["action"].Text, one["result"].Text, one["control"].Text, one["text"].Text, Texts(one["conflicts"]));
    }
    /// <summary>The keys and buttons of an action, as this player has them.</summary>
    public static ActionControl[] Controls(string action, int player = 1) =>
        Host.Function("actions.controls", action, player).List.Select(one => new ActionControl(one["control"].Text, one["text"].Text, one["part"].IsNil ? null : one["part"].Text, Texts(one["schemes"]), one["changed"].Bool)).ToArray();
    /// <summary>Gives an action a key or button at once: <c>SetControl("Jump", "keyboard/j")</c>. An empty text takes it away.</summary>
    public static void SetControl(string action, string control, string part = null, string scheme = null, int? player = null) =>
        Host.Function("actions.set_control", action, control, Engine.Options(("part", part), ("scheme", scheme), ("player", player)));
    /// <summary>Back to the keys that the game came with, for one action or for all.</summary>
    public static void Reset(string action = null, int player = 1) => Host.Function("actions.reset", action, player);
    /// <summary>Keeps the keys and settings that a player chose. The next time they are there by themselves.</summary>
    public static void Save(int player = 1) => Host.Function("actions.save", player);
    /// <summary>Brings back what <see cref="Save"/> kept, for a menu that can be left without saving.</summary>
    public static void Load(int player = 1) => Host.Function("actions.load", player);
    /// <summary>How strongly movements of an action count for this player.</summary>
    public static Sensitivity Sensitivity(string action, int player = 1)
    {
        var one = Host.Function("actions.sensitivity", action, player);
        return new Sensitivity(one["amount"].Number, one["invert_x"].Bool, one["invert_y"].Bool);
    }
    /// <summary>How strongly movements of an action count: 2 turns the camera twice as fast. What is left out stays.</summary>
    public static void SetSensitivity(string action, float? amount = null, bool? invertX = null, bool? invertY = null, int? player = null) =>
        Host.Function("actions.set_sensitivity", action, amount, Engine.Options(("invert_x", invertX), ("invert_y", invertY), ("player", player)));

    /// <summary>Which devices the player uses now: "Keyboard and mouse", "Gamepad" or "Touch". Null before anything was used.</summary>
    public static string Scheme(int player = 1)
    {
        var name = Host.Function("actions.scheme", player);
        return name.IsNil ? null : name.Text;
    }
    /// <summary>The names of all control schemes.</summary>
    public static string[] Schemes() => Texts(Host.Function("actions.schemes"));
    /// <summary>Uses only the keys and buttons of one control scheme. Without a name, the device used last decides again.</summary>
    public static void SetScheme(string scheme = null, int player = 1) => Host.Function("actions.set_scheme", scheme, player);
    /// <summary>Connected devices, or those that one player uses.</summary>
    public static InputDevice[] Devices(int? player = null) =>
        Host.Function("actions.devices", player).List.Select(one => new InputDevice((int)one["id"].Number, one["kind"].Text, one["name"].Text)).ToArray();
    /// <summary>The numbers of all players. The first one is 1.</summary>
    public static int[] Players() => Host.Function("actions.players").List.Select(one => (int)one.Number).ToArray();
    /// <summary>Whoever presses a button on a device that nobody has joins the game with it, until there are <paramref name="most"/> players.</summary>
    public static void StartJoining(int most = 4) => Host.Function("actions.start_joining", most);
    /// <summary>From now on nobody else joins. A player who is alone gets all devices.</summary>
    public static void StopJoining() => Host.Function("actions.stop_joining");
    /// <summary>Takes a player out of the game. Their devices are free again.</summary>
    public static void Leave(int player) => Host.Function("actions.leave", player);
    /// <summary>Gives a device, by its id, to a player.</summary>
    public static void Pair(int player, int device) => Host.Function("actions.pair", player, device);

    static string[] Texts(Data list) => list.List.Select(one => one.Text).ToArray();
}

public static class Audio
{
    /// <summary>Plays a sound. <paramref name="variation"/> changes the pitch at random.</summary>
    public static void Play(string sound, float? volume = null, float? pitch = null, float? variation = null, float? pan = null, Vector? position = null) =>
        Host.Function("audio.play", sound, Engine.Options(("volume", volume), ("pitch", pitch), ("variation", variation), ("pan", pan), ("position", position)));
    /// <summary>Plays music instead of the current one.</summary>
    public static void Music(string sound, float? volume = null, float? fade = null, bool? loop = null) =>
        Host.Function("audio.music", sound, Engine.Options(("volume", volume), ("fade", fade), ("loop", loop)));
    public static void StopMusic(float fade = 0) => Host.Function("audio.stop_music", fade);
    /// <summary>0 to 1 for "music", "effects", "voice" or "interface".</summary>
    public static void SetVolume(string group, float volume) => Host.Function("audio.set_volume", group, volume);
}

public static class Camera
{
    /// <summary>Lets a camera that draws into an image do that again, for those that do it only once. The name is that of its <c>CameraPicture</c>.</summary>
    public static void Draw(string name) => Host.Function("camera.draw", name);
    /// <summary>Where the mouse is in a 2D world.</summary>
    public static Vector Mouse() => Host.Function("camera.mouse").Vector;
    /// <summary>How many pixels wide and high the picture is, as X and Y. For places such as <see cref="Input.Cursor"/>.</summary>
    public static Vector Pixels() => Host.Function("camera.pixels").Vector;
    /// <summary>What the camera sees at a place on screen in pixels, or under the mouse.</summary>
    public static Ray Ray(Vector? pixels = null)
    {
        var ray = Host.Function("camera.ray", pixels);
        return new Ray(ray["origin"].Vector, ray["direction"].Vector);
    }
}

public static class Particles
{
    /// <summary>Shows "fire", "embers", "smoke", "sparks", "explosion", "snow", "rain", "splash", "magic", "glitter", "confetti" or "dust" once.</summary>
    public static void Play(string effect, Vector place, float? scale = null) =>
        Host.Function("particles.play", effect, place, Engine.Options(("scale", scale)));
}

public static class Physics
{
    /// <summary>The first thing in a direction, or null.</summary>
    public static RayHit Raycast(Vector origin, Vector direction, float? distance = null, Entity ignore = null)
    {
        var hit = Host.Function("physics.raycast", origin, direction, distance, ignore);
        return hit.IsNil ? null : new RayHit(hit["object"].Entity, hit["point"].Vector, hit["normal"].Vector, hit["distance"].Number);
    }
    /// <summary>The objects with a collider around a point, for example under the mouse.</summary>
    public static Entity[] At(Vector place) => Engine.Entities(Host.Function("physics.at", place));
    /// <summary>The objects with a collider that reach into a ball or circle.</summary>
    public static Entity[] Near(Vector place, float radius, Entity ignore = null) =>
        Engine.Entities(Host.Function("physics.near", place, radius, ignore));
    /// <summary>Everything in a direction, nearest first. <paramref name="mask"/> says which layers of colliders count.</summary>
    public static RayHit[] RaycastAll(Vector origin, Vector direction, float? distance = null, uint? mask = null, bool sensors = false, Entity ignore = null) =>
        Host.Function("physics.raycast_all", origin, direction, Filter(distance, mask, sensors, ignore, null)).List.Select(Hit).ToArray();
    /// <summary>Moves a ball and gives the first thing it bumps into, or null.</summary>
    public static RayHit Sweep(float radius, Vector place, Vector direction, float? distance = null, uint? mask = null, bool sensors = false, Entity ignore = null) =>
        Hit(Host.Function("physics.sweep", radius, place, direction, Filter(distance, mask, sensors, ignore, null)));
    /// <summary>Moves a box and gives the first thing it bumps into, or null.</summary>
    public static RayHit Sweep(Vector size, Vector place, Vector direction, float? distance = null, uint? mask = null, bool sensors = false, Entity ignore = null, Vector? rotation = null) =>
        Hit(Host.Function("physics.sweep", size, place, direction, Filter(distance, mask, sensors, ignore, rotation)));
    /// <summary>The objects with a collider that reach into a ball or circle. Without <paramref name="sensors"/>, only solid ones.</summary>
    public static Entity[] Overlap(float radius, Vector place, uint? mask = null, bool sensors = false, Entity ignore = null) =>
        Engine.Entities(Host.Function("physics.overlap", radius, place, Filter(null, mask, sensors, ignore, null)));
    /// <summary>The objects with a collider that reach into a box.</summary>
    public static Entity[] Overlap(Vector size, Vector place, uint? mask = null, bool sensors = false, Entity ignore = null, Vector? rotation = null) =>
        Engine.Entities(Host.Function("physics.overlap", size, place, Filter(null, mask, sensors, ignore, rotation)));

    static Data Filter(float? distance, uint? mask, bool sensors, Entity ignore, Vector? rotation) => Engine.Options(
        ("distance", distance), ("mask", mask), ("sensors", sensors), ("ignore", ignore), ("rotation", rotation));

    static RayHit Hit(Data hit) => hit.IsNil ? null
        : new RayHit(hit["object"].Entity, hit["point"].Vector, hit["normal"].Vector, hit["distance"].Number) { Collider = hit["collider"].Entity };

    public static void SetGravity(Vector gravity) => Host.Function("physics.set_gravity", gravity);
}

public static class Display
{
    /// <summary>Whether the game fills the whole screen now. The player can change that too, with F11, Alt+Enter or in a browser with Escape.</summary>
    public static bool FullScreen() => Host.Function("display.full_screen").Bool;
    /// <summary>Shows the game on the whole screen, or in its window again, for example from a settings menu. Browsers allow it only right after a click or a key.</summary>
    public static void SetFullScreen(bool on) => Host.Function("display.set_full_screen", on);
}

public static class Quality
{
    /// <summary>How much the picture may cost on this computer: "lowest", "low", "medium", "high" or "ultra".</summary>
    public static string Get() => Host.Function("quality.get").Text;
    /// <summary>Changes it to "lowest", "low", "medium", "high" or "ultra", for example from a settings menu.</summary>
    public static void Set(string name) => Host.Function("quality.set", name);
    /// <summary>With true the picture gets cheaper by itself when the game stays below 50 pictures a second: first a 3D picture is drawn smaller, and larger again when there is room, then the quality steps down. It never steps up by itself.</summary>
    public static void Auto(bool on) => Host.Function("quality.auto", on);
    /// <summary>How large the images on models are: "full", "half", "quarter", or "auto" to go with the quality.</summary>
    public static void Textures(string size) => Host.Function("quality.textures", size);
    /// <summary>How fine one part of the picture is, such as "shadows": "off", "low", "medium", "high" or "ultra".</summary>
    public static string Part(string part) => Host.Function("quality.part", part).Text;
    /// <summary>Sets one part of the picture on its own, such as "shadows" to "low". With "auto" it goes with the quality again.</summary>
    public static void SetPart(string part, string name) => Host.Function("quality.set_part", part, name);
    /// <summary>How much of the window's width and height is drawn now: 1 is all of it. Texts and buttons are always drawn in full.</summary>
    public static float Resolution() => Host.Function("quality.resolution").Number;
    /// <summary>Draws so much of the window's width and height, 0.25 to 2. More than 1 smooths everything, 0 goes with the quality again.</summary>
    public static void SetResolution(float share) => Host.Function("quality.set_resolution", share);
    /// <summary>How many pictures a second the game draws at most, 0 for as many as the display shows.</summary>
    public static int FrameLimit() => (int)Host.Function("quality.frame_limit").Number;
    /// <summary>Draws at most so many pictures a second, such as 30, 60 or 120. Saves power and keeps a computer or phone cool. 0 is as many as the display shows.</summary>
    public static void SetFrameLimit(int most) => Host.Function("quality.set_frame_limit", most);
    /// <summary>How many pictures a second a paused game draws at most, 0 for as many as otherwise.</summary>
    public static int PausedFrameLimit() => (int)Host.Function("quality.paused_frame_limit").Number;
    /// <summary>Draws at most so many pictures a second while the game is paused, such as 30. 0 is as many as otherwise.</summary>
    public static void SetPausedFrameLimit(int most) => Host.Function("quality.set_paused_frame_limit", most);
    /// <summary>Whether a script said that the game is paused, with SetResting.</summary>
    public static bool IsResting() => Host.Function("quality.is_resting").Bool;
    /// <summary>Tells the engine that the game is paused though its time goes on. Then the limit for paused games counts.</summary>
    public static void SetResting(bool on) => Host.Function("quality.set_resting", on);
    /// <summary>Whether each picture waits for the display to begin its next turn, known as vertical sync or V-Sync.</summary>
    public static bool WaitForDisplay() => Host.Function("quality.wait_for_display").Bool;
    /// <summary>With false, pictures are shown at once instead of waiting for the display (V-Sync off): as many as the computer can, up to the frame limit. Fast movement can then show a horizontal tear. Browsers always wait.</summary>
    public static void SetWaitForDisplay(bool on) => Host.Function("quality.set_wait_for_display", on);
    /// <summary>The graphics library that draws the game now: "vulkan", "directx", "opengl" or "metal", in browsers "webgpu" or "webgl". Empty in the editor.</summary>
    public static string Graphics() => Host.Function("quality.graphics").Text;
    /// <summary>The graphics libraries that a player can choose from here. Empty where there is no choice, as in the editor.</summary>
    public static string[] GraphicsChoices() => Host.Function("quality.graphics_choices").List.Select(one => one.Text).ToArray();
    /// <summary>The graphics library that was asked for with SetGraphics. Until the game starts again, Graphics can be another.</summary>
    public static string WantedGraphics() => Host.Function("quality.wanted_graphics").Text;
    /// <summary>Asks for one of GraphicsChoices. It is kept and counts from the next start on, so offer Restart() with it.</summary>
    public static void SetGraphics(string name) => Host.Function("quality.set_graphics", name);
    /// <summary>Whether the quality steps down by itself.</summary>
    public static bool IsAuto() => Host.Function("quality.is_auto").Bool;
}

public static class Style
{
    /// <summary>How the game is drawn: "stylized", "low poly" or "pixel art".</summary>
    public static string Get() => Host.Function("style.get").Text;
    /// <summary>Draws the whole game "stylized", "low poly" with flat facets and plain colors, or in 2D "pixel art" with the images whose names end with "_pixel".</summary>
    public static void Set(string name) => Host.Function("style.set", name);
    /// <summary>Whether the picture is made of colored letters.</summary>
    public static bool IsAscii() => Host.Function("style.is_ascii").Bool;
    /// <summary>Shows the whole game as colored letters, whatever its style is. The interface stays as it is.</summary>
    public static void SetAscii(bool on) => Host.Function("style.set_ascii", on);
    /// <summary>Whether objects with a fake 3D version show that instead of their model.</summary>
    public static bool IsFake3d() => Host.Function("style.is_fake_3d").Bool;
    /// <summary>Shows the fake 3D version of all objects that have one, or their models again. The editor makes them for a whole scene.</summary>
    public static void SetFake3d(bool on) => Host.Function("style.set_fake_3d", on);
}

public static class Scene
{
    /// <summary>The name of the scene that is shown.</summary>
    public static string Name() => Host.Function("scene.name").Text;
    /// <summary>Leaves this scene and shows another one. If that is not loaded yet, this scene goes on until it is.</summary>
    public static void Load(string name) => Host.Function("scene.load", name);
    /// <summary>The names of all scenes of the game, for example for a choice of levels.</summary>
    public static string[] Names() => Host.Function("scene.names").List.Select(name => name.Text).ToArray();
    /// <summary>Adds everything in another scene to this one, which goes on. Gives its objects that are in no other.</summary>
    public static Entity[] Add(string name, Vector? position = null) => Engine.Entities(Host.Function("scene.add", name, position));
    public static void Restart() => Host.Function("scene.restart");
}

public static class Loading
{
    /// <summary>Whether a scene, a prefab, a model or an image is loaded with everything in it. Until then it can be used already, but it is not shown, or only parts of it.</summary>
    public static bool IsReady(string name) => Host.Function("loading.is_ready", name).Bool;
    /// <summary>Loads a scene, a prefab, a model or an image before all others, because the game needs it soon.</summary>
    public static void Start(string name) => Host.Function("loading.start", name);
    /// <summary>How much of a scene, a prefab, a model or an image is loaded, from 0 to 1.</summary>
    public static float Progress(string name) => Host.Function("loading.progress", name).Number;
    /// <summary>How much of the whole game is loaded, from 0 to 1.</summary>
    public static float Progress() => Host.Function("loading.progress").Number;
}

public static class Sky
{
    /// <summary>Gives the game a ready-made sky and turns its sun to suit: "Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora" or "Candy".</summary>
    public static void Set(string name) => Host.Function("sky.set", name);
}

public static class Material
{
    /// <summary>Changes a value of a material's shader file for everything that has the material, until the game ends: <c>Material.Set("glass", "tint", "#c2410c")</c>. A default Data makes it as the shader file says.</summary>
    public static void Set(string material, string name, Data value) => Host.Function("material.set", material, name, value);

    /// <summary>A value of a material's shader file. Two or four numbers are a List.</summary>
    public static Data Get(string material, string name) => Host.Function("material.get", material, name);
}

public static class Water
{
    /// <summary>How high the surface of the water at a place is right now, with its waves, or null where there is no water. For boats and swimmers.</summary>
    public static float? Height(Vector place)
    {
        var height = Host.Function("water.height", place);
        return height.IsNil ? null : height.Number;
    }
}

public static class Save
{
    /// <summary>Keeps a value for the next time the game is played: a number, text, true or false, a vector or a table of them. A default Data forgets it. The name is made of letters, digits, - and _.</summary>
    public static void Write(string name, Data value) => Host.Function("save.write", name, value);

    /// <summary>What Write kept under this name. IsNil says that there is nothing.</summary>
    public static Data Read(string name) => Host.Function("save.read", name);
}

/// <summary>Objects with a Meltable, which get hot, glow, run down and get holes. Rock softens at a heat of 1.5, and nothing gets hotter than 3.</summary>
public static class Melt
{
    /// <summary>Heats everything Meltable around a place, or along a line to a second place, where share of the heat arrives, from 0 to 1. For something that goes on, multiply the heat with the seconds that passed. Gives whether anything was there.</summary>
    public static bool Heat(Vector place, float radius, float heat, Vector? to = null, float? share = null) =>
        Host.Function("melt.heat", place, radius, heat, to, share).Bool;
    /// <summary>Cuts a glowing crater into everything Meltable around a place at once. With a direction in toss, such as hit.Normal * 6, hot pieces fly off at that speed. Gives whether anything was there.</summary>
    public static bool Blast(Vector place, float radius, float? power = null, Vector? toss = null) =>
        Host.Function("melt.blast", place, radius, power, toss).Bool;
    /// <summary>The first Meltable thing in a direction, seen through its holes, or null.</summary>
    public static RayHit Ray(Vector origin, Vector direction, float? distance = null)
    {
        var hit = Host.Function("melt.ray", origin, direction, distance);
        return hit.IsNil ? null : new RayHit(hit["object"].Entity, hit["point"].Vector, hit["normal"].Vector, hit["distance"].Number);
    }
    /// <summary>How hot a Meltable thing is at a place: 0 is cold, 3 is white hot.</summary>
    public static float Temperature(Vector place) => Host.Function("melt.temperature", place).Number;
    /// <summary>How much of a Meltable object is gone, from 0 to 1.</summary>
    public static float Gone(Entity thing) => Host.Function("melt.gone", thing).Number;
    /// <summary>Whether an object still glows somewhere, or anything at all.</summary>
    public static bool IsHot(Entity thing = null) => Host.Function("melt.is_hot", thing).Bool;
    /// <summary>Makes an object whole and cold again, or everything.</summary>
    public static void Reset(Entity thing = null) => Host.Function("melt.reset", thing);
}

/// <summary>The ground of a Terrain, which can be dug while the game runs. Kinds of ground are "auto", "grass", "sand", "rock", "earth" and "bare".</summary>
/// <summary>A way around everything solid.</summary>
/// <param name="Points">Its corners, from start to end.</param>
/// <param name="Length">In meters.</param>
/// <param name="Complete">False when it ends as close as one gets.</param>
public sealed record Way(Vector[] Points, float Length, bool Complete);

/// <summary>
/// What an object that walks is doing. <paramref name="Goal"/> is null without
/// one, <paramref name="Left"/> is in meters, and <paramref name="Points"/> are
/// the corners that are still ahead.
/// </summary>
public sealed record WalkState(
    bool Walking, bool Arrived, bool Searching, bool Reachable, bool Paused, bool Crossing, Vector? Goal, float Left, Vector Velocity, Vector[] Points);

/// <summary>
/// Where figures can walk. The questions are for the figure of <c>agent</c>, an
/// object with a NavAgent, or for the first NavAgent of the scene.
/// </summary>
public static class Nav
{
    /// <summary>The way from one place to another, or null if there is no ground close to one of them.</summary>
    public static Way Path(Vector from, Vector to, Entity agent = null)
    {
        var way = Host.Function("nav.path", from, to, For(agent));
        return way.IsNil ? null : new Way(Places(way["points"]), way["length"].Number, way["complete"].Bool);
    }
    /// <summary>The closest place where a figure can stand, or null.</summary>
    public static Vector? Nearest(Vector place, float distance = 5, Entity agent = null) =>
        Maybe(Host.Function("nav.nearest", place, distance, For(agent)));
    /// <summary>Some place that can be reached from another one, or null. For figures that wander about.</summary>
    public static Vector? Random(Vector place, float distance = 10, Entity agent = null) =>
        Maybe(Host.Function("nav.random", place, distance, For(agent)));
    /// <summary>Walks straight from one place towards another and gives where a wall or an edge stops it, or null if nothing does.</summary>
    public static Vector? Ray(Vector from, Vector to, Entity agent = null) =>
        Maybe(Host.Function("nav.ray", from, to, For(agent)));
    /// <summary>Whether everything is worked out. After changes, that takes a moment.</summary>
    public static bool Ready => Host.Function("nav.ready").Bool;

    static Data For(Entity agent) => Engine.Options(("agent", agent));
    static Vector? Maybe(Data place) => place.IsNil ? null : place.Vector;
    internal static Vector[] Places(Data places) => places.List.Select(place => place.Vector).ToArray();
}

public static class Net
{
    /// <summary>
    /// Opens this game for others, who join with a code. This computer is the host then and decides what happens. Once it is
    /// open, <see cref="Script.OnNet"/> tells the code. Without a lobby here or in the project's settings, this computer is
    /// the lobby, for players in the same network.
    /// </summary>
    public static void Host(string name = null, int? players = null, string lobby = null, bool? relayOnly = null) =>
        Internal.Host.Function("net.host", Engine.Options(("name", name), ("players", (float?)players), ("lobby", lobby), ("relay_only", relayOnly)));
    /// <summary>Joins the game of somebody else, whose scene is shown then. Without a code, it is the newest open game in the same network.</summary>
    public static void Join(string code = null, string name = null, string lobby = null, bool? relayOnly = null) =>
        Internal.Host.Function("net.join", code, Engine.Options(("name", name), ("lobby", lobby), ("relay_only", relayOnly)));
    /// <summary>Ends playing together from this side. If this computer is the host, it ends for all.</summary>
    public static void Leave() => Internal.Host.Function("net.leave");
    /// <summary>"off", "connecting", "hosting" or "joined".</summary>
    public static string State() => Internal.Host.Function("net.state").Text;
    /// <summary>Whether this computer decides what happens: that of the host, and always while nobody plays together.</summary>
    public static bool IsHost() => Internal.Host.Function("net.is_host").Bool;
    /// <summary>The code with which others join, or empty text.</summary>
    public static string Code() => Internal.Host.Function("net.code").Text;
    /// <summary>The number of the player at this computer. The host is 1, also while nobody plays together.</summary>
    public static int Player() => (int)Internal.Host.Function("net.player").Number;
    /// <summary>All who play together.</summary>
    public static NetPlayer[] Players() =>
        Internal.Host.Function("net.players").List.Select(one => new NetPlayer((int)one["id"].Number, one["name"].Text, one["ping"].Number)).ToArray();
    /// <summary>The address of this computer in its own network. Others there can join with it as lobby. Empty in browsers.</summary>
    public static string Address() => Internal.Host.Function("net.address").Text;
    /// <summary>Whether others can still join the game of this host.</summary>
    public static void SetOpen(bool open) => Internal.Host.Function("net.set_open", open);
    /// <summary>Sends a player away. Only the host can do that.</summary>
    public static void Kick(int player, string reason = null) => Internal.Host.Function("net.kick", player, reason);
    /// <summary>Makes the network worse, to try the game: seconds of delay, how many more by chance, and which part gets lost, from 0 to 1.</summary>
    public static void Simulate(float delay, float jitter = 0, float loss = 0) => Internal.Host.Function("net.simulate", delay, jitter, loss);
}

/// <summary>Somebody who plays together with others. <paramref name="Ping"/> is how many seconds a message takes to the host and back.</summary>
public sealed record NetPlayer(int Id, string Name, float Ping);

public static class Terrain
{
    /// <summary>Digs a ball out of the ground. <paramref name="rough"/>, 0 to 1, makes the walls uneven. Gives how many cubic meters went away, 0 when nothing was there.</summary>
    public static float Dig(Vector place, float radius, float? rough = null) =>
        Host.Function("terrain.dig", place, radius, rough).Number;
    /// <summary>Digs a round tunnel between two places. Gives how many cubic meters went away.</summary>
    public static float Tunnel(Vector from, Vector to, float radius, float? rough = null) =>
        Host.Function("terrain.tunnel", from, to, radius, rough).Number;
    /// <summary>Adds a ball of ground, usually earth. Gives how many cubic meters were added.</summary>
    public static float Add(Vector place, float radius, string kind = null, float? rough = null) =>
        Host.Function("terrain.add", place, radius, kind, rough).Number;
    /// <summary>Changes what the ground around a place is made of, without its shape.</summary>
    public static void Paint(Vector place, float radius, string kind) => Host.Function("terrain.paint", place, radius, kind);
    /// <summary>Takes bumps and edges away, as a brush does that is held there for some seconds.</summary>
    public static void Smooth(Vector place, float radius, float? seconds = null) => Host.Function("terrain.smooth", place, radius, seconds);
    /// <summary>Brings the ground around a place to its height, as a brush does that is held there for some seconds.</summary>
    public static void Flatten(Vector place, float radius, float? seconds = null) => Host.Function("terrain.flatten", place, radius, seconds);
    /// <summary>Whether a place is inside the ground.</summary>
    public static bool IsSolid(Vector place) => Host.Function("terrain.is_solid", place).Bool;
    /// <summary>How many meters a place is inside the ground, negative outside, or null without a Terrain.</summary>
    public static float? Depth(Vector place) => Maybe(Host.Function("terrain.depth", place));
    /// <summary>What the ground is painted with there, "bare" for what was dug free, or null where no ground is.</summary>
    public static string Kind(Vector place)
    {
        var kind = Host.Function("terrain.kind", place);
        return kind.IsNil ? null : kind.Text;
    }
    /// <summary>The height of the first floor below a place, also inside of caves, or null.</summary>
    public static float? Floor(Vector place) => Maybe(Host.Function("terrain.floor", place));
    /// <summary>Everything that was dug, added and painted since the scene started. Keep it with <see cref="Save.Write"/>.</summary>
    public static string Changes() => Host.Function("terrain.changes").Text;
    /// <summary>Brings back what <see cref="Changes"/> gave.</summary>
    public static void Restore(string changes) => Host.Function("terrain.restore", changes);
    /// <summary>Undoes everything that was dug, added and painted since the scene started.</summary>
    public static void Reset() => Host.Function("terrain.reset");

    static float? Maybe(Data number) => number.IsNil ? null : number.Number;
}

/// <summary>The tiles of a Tilemap, which can change while the game runs. A tile is called as in the tileset, with ", mirrored", ", turned" or ", upside down" behind it if it is turned. Without a layer, reading looks at the one in front, and writing changes the one that figures stand on.</summary>
public static class Tiles
{
    /// <summary>The name of the tile at a place, or null.</summary>
    public static string Get(Vector place, string layer = null)
    {
        var tile = Host.Function("tiles.get", place, layer);
        return tile.IsNil ? null : tile.Text;
    }
    /// <summary>Puts a tile there. Null takes it away. Gives whether anything changed.</summary>
    public static bool Set(Vector place, string tile, string layer = null) => Host.Function("tiles.set", place, tile, layer).Bool;
    /// <summary>Puts a tile into every place between two corners. Null takes them away. Gives how many changed.</summary>
    public static int Fill(Vector from, Vector to, string tile, string layer = null) => (int)Host.Function("tiles.fill", from, to, tile, layer).Number;
    /// <summary>Takes away the tile there, or all whose middle is not farther away than the radius. Gives how many went away.</summary>
    public static int Remove(Vector place, float radius = 0, string layer = null) => (int)Host.Function("tiles.remove", place, radius, layer).Number;
    /// <summary>Whether figures cannot go there because of a tile.</summary>
    public static bool IsSolid(Vector place) => Host.Function("tiles.is_solid", place).Bool;
    /// <summary>The middle of the tile at a place, also where none is, or null without a Tilemap.</summary>
    public static Vector? Center(Vector place) => Maybe(Host.Function("tiles.center", place));
    /// <summary>How wide and high a tile is in the world, or null without a Tilemap.</summary>
    public static Vector? Size() => Maybe(Host.Function("tiles.size"));
    /// <summary>The middle of every tile with this name, however it is turned. For coins, doors and enemies that are painted into the level.</summary>
    public static Vector[] Find(string tile, string layer = null) => Host.Function("tiles.find", tile, layer).List.Select(place => place.Vector).ToArray();
    /// <summary>Everything that scripts changed about the tiles since the scene started. Keep it with <see cref="Save.Write"/>.</summary>
    public static string Changes() => Host.Function("tiles.changes").Text;
    /// <summary>Brings back what <see cref="Changes"/> gave.</summary>
    public static void Restore(string changes) => Host.Function("tiles.restore", changes);
    /// <summary>Undoes everything that scripts changed about the tiles since the scene started.</summary>
    public static void Reset() => Host.Function("tiles.reset");

    static Vector? Maybe(Data place) => place.IsNil ? null : place.Vector;
}

public static class Time
{
    /// <summary>Seconds since the last frame.</summary>
    public static float Delta() => Host.Function("time.delta").Number;
    /// <summary>Seconds since the game started.</summary>
    public static double Now() => Host.Function("time.now").Double;
    /// <summary>1 is normal, 0.5 is slow motion, 0 stops everything.</summary>
    public static void SetSpeed(float speed) => Host.Function("time.set_speed", speed);
}

public static class Ui
{
    /// <summary>Whether the mouse is over a part of the interface.</summary>
    public static bool Hovered() => Host.Function("ui.hovered").Bool;
    /// <summary>How many units wide and high the screen is, as X and Y. The shorter side always has 720.</summary>
    public static Vector Size() => Host.Function("ui.size").Vector;
    /// <summary>Chooses a button or slider for the arrow keys and gamepads, or none.</summary>
    public static void Focus(Entity entity = null) => Host.Function("ui.focus", entity);
    /// <summary>Changes the theme of the whole interface: <c>Ui.Theme("Candy")</c>, or only some of it: <c>Ui.Theme(null, new { corner = 20 })</c>. The names are Midnight, Daylight, Candy, Terminal, Parchment and Contrast.</summary>
    public static void Theme(string name = null, object changes = null) => Host.Function("ui.theme", name, Data.Of(changes));
}

/// <summary>An object of the game.</summary>
public sealed class Entity : IEquatable<Entity>
{
    internal readonly ulong Id;

    internal Entity(ulong id) => Id = id;

    Data Get(string name) => Host.Call(Host.Kinds.Get, name, this);
    void Set(string name, Data value) => Host.Call(Host.Kinds.Set, name, this, value);

    /// <summary>The name from the editor.</summary>
    public string Name { get => Get("name").Text; set => Set("name", value); }
    /// <summary>The place inside its parent. Change it as a whole.</summary>
    public Vector Position { get => Get("position").Vector; set => Set("position", value); }
    /// <summary>The place in the world, whatever its parent is.</summary>
    public Vector WorldPosition { get => Get("world_position").Vector; set => Set("world_position", value); }
    /// <summary>In degrees around X, Y and Z.</summary>
    public Vector Rotation { get => Get("rotation").Vector; set => Set("rotation", value); }
    public Vector Scale { get => Get("scale").Vector; set => Set("scale", value); }
    /// <summary>Whether it takes part in the game, with everything inside. If false, it is neither seen, heard nor touched, its scripts rest, and <see cref="Engine.Find"/> does not find it.</summary>
    public bool Active { get => Get("active").Bool; set => Set("active", value); }
    /// <summary>The object it belongs to, or null.</summary>
    public Entity Parent { get => Get("parent").Entity; set => Set("parent", value); }
    public Entity[] Children => Engine.Entities(Get("children"));
    /// <summary>Where it looks, with a length of 1.</summary>
    public Vector Forward => Get("forward").Vector;
    public Vector Right => Get("right").Vector;
    public Vector Up => Get("up").Vector;

    /// <summary>The number of the player that an object with Networked belongs to, normally 1, the host. Only the host can change it.</summary>
    public int Player { get => (int)Get("player").Number; set => Set("player", value); }
    /// <summary>Whether this computer moves the object and decides about it. Always true while nobody plays together.</summary>
    public bool IsMine => Get("is_mine").Bool;
    /// <summary>
    /// Sends a message to the same object on the other computers, whose scripts hear it in <see cref="Script.OnNetMessage"/>.
    /// The host reaches all others, or one with <paramref name="to"/>. They reach only the host. A <paramref name="quick"/>
    /// one may get lost, but never holds up newer ones.
    /// </summary>
    public void NetSend(string name, object value = null, int? to = null, bool quick = false) =>
        Host.Call(Host.Kinds.Method, "net_send", this, name, Data.Of(value), Engine.Options(("to", (float?)to), ("quick", quick)));
    /// <summary>Keeps a value the same for all players, also for those who join later. The host and the object's player can change it.</summary>
    public void Share(string name, object value) => Host.Call(Host.Kinds.Method, "share", this, name, Data.Of(value));
    /// <summary>The value that <see cref="Share"/> keeps for all players.</summary>
    public Data Shared(string name) => Host.Call(Host.Kinds.Method, "shared", this, name);

    /// <summary>In meters per second.</summary>
    public Vector Velocity { get => Get("velocity").Vector; set => Set("velocity", value); }
    /// <summary>The turning speed in degrees per second around X, Y and Z.</summary>
    public Vector Spin { get => Get("spin").Vector; set => Set("spin", value); }
    /// <summary>In kilograms, or null without a RigidBody.</summary>
    public float? Mass => Get("mass") is { IsNil: false } mass ? mass.Number : null;
    /// <summary>Whether an object with a CharacterController stands on something, or one with CarPhysics or PlanePhysics on its wheels.</summary>
    public bool Grounded => Get("grounded").Bool;
    /// <summary>Whether an object with Swimming is in water that is deep enough to swim. Its velocity then moves it up and down too.</summary>
    public bool Swimming => Get("swimming").Bool;
    /// <summary>Whether an object with Climbing holds on to something with Climbable.</summary>
    public bool Climbing => Get("climbing").Bool;
    /// <summary>What it rides, or null.</summary>
    public Entity Riding => Get("riding").Entity;
    /// <summary>How fast an object with CarPhysics drives, in meters per second. Below zero when it backs up.</summary>
    public float CarSpeed => Get("car_speed").Number;
    /// <summary>How much the tires of an object with CarPhysics slide, from 0 to 1.</summary>
    public float Sliding => Get("sliding").Number;
    /// <summary>How fast an object with PlanePhysics flies, in meters per second.</summary>
    public float AirSpeed => Get("air_speed").Number;
    /// <summary>How fast an object with PlanePhysics gets higher, in meters per second. Below zero when it sinks.</summary>
    public float Climb => Get("climb").Number;
    /// <summary>How far an object with PlanePhysics leans to the right, in degrees.</summary>
    public float Bank => Get("bank").Number;
    /// <summary>How far the wings of an object with PlanePhysics have lost the air, from 0 to 1. It is too slow, or its nose is too high.</summary>
    public float Stalled => Get("stalled").Number;

    /// <summary>What a UiText or a Text2d says.</summary>
    public string Text { get => Get("text").Text; set => Set("text", value ?? ""); }
    /// <summary>Which picture of a Text2d is shown, counted from 0.</summary>
    public int Picture { get => (int)Get("picture").Number; set => Set("picture", value); }
    /// <summary>The name of a UiIcon, such as "heart", or "" for none.</summary>
    public string Icon { get => Get("icon").Text; set => Set("icon", value ?? ""); }
    /// <summary>Whether an interface element and everything inside is shown.</summary>
    public bool Visible { get => Get("visible").Bool; set => Set("visible", value); }
    /// <summary>0 to 1, for an interface element and everything inside.</summary>
    public float Opacity { get => Get("opacity").Number; set => Set("opacity", value); }
    /// <summary>How full a UiBar is, from 0 to 1.</summary>
    public float Value { get => Get("value").Number; set => Set("value", value); }
    /// <summary>Whether a UiToggle, such as a switch, a checkbox or a tab, is on.</summary>
    public bool On { get => Get("on").Bool; set => Set("on", value); }
    /// <summary>Which option of a UiChoice is chosen, counted from 0.</summary>
    public int Choice { get => (int)Get("choice").Number; set => Set("choice", value); }
    /// <summary>How many units a UiScroll was moved.</summary>
    public float Scroll { get => Get("scroll").Number; set => Set("scroll", value); }
    /// <summary>Whether the player writes in this UiField.</summary>
    public bool Writing { get => Get("writing").Bool; set => Set("writing", value); }
    /// <summary>Whether the mouse is over this button or slider, or keys or a gamepad chose it. For buttons that show it in their own way.</summary>
    public bool Hovered => Get("hovered").Bool;
    /// <summary>Whether the mouse or a finger holds this button or slider down.</summary>
    public bool Held => Get("held").Bool;
    /// <summary>Where the finger or the mouse is that holds this button, seen from its middle: X to the right and Y up, with 1 at its edges and more outside, or null when nothing holds it. For a stick on a touch screen.</summary>
    public Vector? HeldAt => Get("held_at") is { IsNil: false } at ? at.Vector : null;
    /// <summary>The button or slider that the finger or the mouse is on while it holds this one, or null. For pulling something onto another button.</summary>
    public Entity HeldOver => Get("held_over").Entity;
    /// <summary>Whether keys or a gamepad chose this button or slider.</summary>
    public bool Focused => Get("focused").Bool;
    /// <summary>Whether a UiButton can be pressed.</summary>
    public bool Enabled { get => Get("enabled").Bool; set => Set("enabled", value); }

    /// <summary>The name of the animation or state that is shown, or null.</summary>
    public string Animation => Get("animation").Text;
    /// <summary>The names that <see cref="Play"/> knows.</summary>
    public string[] Animations => Get("animations").List.Select(name => name.Text).ToArray();

    /// <summary>Whether it is still in the game.</summary>
    public bool Exists => Host.TryCall(Host.Kinds.Get, "name", out _, this);

    Data Method(string name, params ReadOnlySpan<Data> values)
    {
        Span<Data> all = new Data[values.Length + 1];
        all[0] = this;
        values.CopyTo(all[1..]);
        return Host.Call(Host.Kinds.Method, name, all);
    }

    /// <summary>Removes the object and everything that belongs to it, after all scripts have run.</summary>
    public void Destroy() => Method("destroy");
    /// <summary>Keeps the object when another scene is loaded.</summary>
    public void Keep() => Method("keep");
    /// <summary>Turns towards a place in the world.</summary>
    public void LookAt(Vector place) => Method("look_at", place);
    /// <summary>Turns by an angle in degrees around its own X, Y and Z.</summary>
    public void Turn(Vector degrees) => Method("turn", degrees);
    /// <summary>Moves a body somewhere else without touching what is in between, and stops it.</summary>
    public void Teleport(Vector place) => Method("teleport", place);
    /// <summary>Walks to a place, around walls and other figures, and stops <paramref name="distance"/> meters before it. Then <see cref="Script.OnArrive"/> is called. Uses the object's NavAgent, or gives it one.</summary>
    public void WalkTo(Vector place, float? distance = null) => Method("walk_to", place, distance);
    /// <summary>Walks after an object, around walls and other figures, and stops <paramref name="distance"/> meters before it.</summary>
    public void WalkTo(Entity target, float? distance = null) => Method("walk_to", target, distance);
    /// <summary>Ends what <see cref="WalkTo(Vector, float?)"/> began, and what its NavAgent follows.</summary>
    public void StopWalking() => Method("stop_walking");
    /// <summary>Stands still, or walks on to the same goal.</summary>
    public void PauseWalking(bool on) => Method("pause_walking", on);
    /// <summary>All about an object that walks, or null without a NavAgent.</summary>
    public WalkState WalkState
    {
        get
        {
            var now = Method("walk_state");
            return now.IsNil ? null : new WalkState(
                now["walking"].Bool, now["arrived"].Bool, now["searching"].Bool, now["reachable"].Bool, now["paused"].Bool, now["crossing"].Bool,
                now["goal"].IsNil ? null : now["goal"].Vector, now["left"].Number, now["velocity"].Vector, Nav.Places(now["points"]));
        }
    }
    /// <summary>Whether an object with a NavAgent is on its way to a goal.</summary>
    public bool Walking => Get("walking").Bool;
    /// <summary>Whether an object with a NavAgent came to its goal.</summary>
    public bool Arrived => Get("arrived").Bool;
    /// <summary>How many meters an object with a NavAgent still has to walk.</summary>
    public float WayLeft => Get("way_left").Number;
    /// <summary>Drives an object with CarPhysics until it is told otherwise. <paramref name="throttle"/> goes from -1, brake and back, to 1, and <paramref name="steer"/> from -1, left, to 1, right.</summary>
    public void Drive(float throttle, float steer, bool handbrake = false) => Method("drive", throttle, steer, handbrake);
    /// <summary>Flies an object with PlanePhysics until it is told otherwise. <paramref name="throttle"/> goes from 0 to 1, <paramref name="pitch"/> from -1, nose down, to 1, nose up, and <paramref name="roll"/> and <paramref name="yaw"/>, the rudder, from -1, left, to 1, right. <paramref name="flaps"/> go from 0, in, to 1, out. Roll and yaw also steer on the ground, where the brake works.</summary>
    public void Fly(float throttle, float pitch, float roll, float yaw = 0, float flaps = 0, bool brake = false) =>
        Method("fly", throttle, pitch, roll, yaw, flaps, brake);
    /// <summary>From now on the scripts of the object hear when players use an action, or any: see <see cref="Script.OnPerform"/> and <see cref="Script.OnAction"/>. The component HearsActions does the same.</summary>
    public void HearAction(string action = null, int? player = null) => Method("hear_action", action, player);
    /// <summary>The scripts of the object no longer hear an action, or any.</summary>
    public void IgnoreAction(string action = null) => Method("ignore_action", action);
    /// <summary>Gives a body a single push. Heavier ones move less.</summary>
    public void Push(Vector impulse) => Method("push", impulse);
    /// <summary>Pushes a body all the time, until it is changed.</summary>
    public void SetForce(Vector force) => Method("set_force", force);
    /// <summary>Changes the opacity of an interface element and everything inside over some time.</summary>
    public void Fade(float opacity, float seconds = 0.3f) => Method("fade", opacity, seconds);
    /// <summary>Whether the object's AudioSource makes a sound now.</summary>
    public bool Playing => Get("playing").Bool;
    /// <summary>Changes how the object's AudioSource sounds while it plays. <see cref="SetComponent"/> would start it from the beginning, and so does <paramref name="restart"/>.</summary>
    public void Tune(float? volume = null, float? pitch = null, float? pan = null, bool? paused = null, bool? restart = null) =>
        Method("tune", Engine.Options(("volume", volume), ("pitch", pitch), ("pan", pan), ("paused", paused), ("restart", restart)));
    /// <summary>Adds another object like this one, with everything inside, and gives it. It has no parent. Its scripts begin anew with the values from the editor.</summary>
    public Entity Copy(Vector? position = null, Vector? rotation = null) => Method("copy", position, rotation).Entity;
    /// <summary>Starts or stops the object's ParticleEmitter.</summary>
    public void Emit(bool on) => Method("emit", on);

    /// <summary>A copy of a component's settings, or nil: <c>Get("PointLight")["intensity"].Number</c>.</summary>
    public Data GetComponent(string component) => Method("get", component);
    /// <summary>Changes some settings of a component, and adds it if it is missing: <c>SetComponent("PointLight", new { intensity = 5 })</c>.</summary>
    public void SetComponent(string component, object changes = null) => Method("set", component, Data.Of(changes));
    /// <summary>Takes a component away.</summary>
    public void RemoveComponent(string component) => Method("remove", component);

    /// <summary>Changes a value of the shader file that the object's material names, only for this object and everything inside it: <c>SetShader("fill", 0.5f)</c>. Colors can be text such as <c>"#c2410c"</c>. A default Data makes it as the material says again.</summary>
    public void SetShader(string name, Data value) => Method("set_shader", name, value);
    /// <summary>A value of the shader file that the object's material names. Two or four numbers are a List.</summary>
    public Data GetShader(string name) => Method("get_shader", name);

    /// <summary>Changes a variable of the object's geometry nodes, only for this object: <c>SetGeometry("height", 2)</c>. A curve takes a list of vectors: <c>SetGeometry("path", new[] { a, b })</c>. Without a value it is as in the file again. The model is built in the background and shows a moment later.</summary>
    public void SetGeometry(string name, object value = null) => Method("set_geometry", name, Data.Of(value));
    /// <summary>A variable of the object's geometry nodes: its own value, or else that of the file. A curve is a list of vectors: <c>GetGeometry("path")[0].Vector</c>.</summary>
    public Data GetGeometry(string name) => Method("get_geometry", name);

    /// <summary>A variable of a script made of nodes on this object: <c>Variable("points")</c>. A default Data if none has it.</summary>
    public Data Variable(string name) => Method("variable", name);
    /// <summary>Changes a variable of a script made of nodes on this object.</summary>
    public void SetVariable(string name, Data value) => Method("set_variable", name, value);

    /// <summary>Changes to an animation of the object or of what belongs to it. Does nothing if it is playing already.</summary>
    public void Play(string animation, float? fade = null, float? speed = null, bool? loop = null, bool? restart = null) =>
        Method("play", animation, Engine.Options(("fade", fade), ("speed", speed), ("loop", loop), ("restart", restart)));
    /// <summary>Changes to the pictures of an animation that look to where the object goes, for sprites made with 4 or 8 sides: <c>PlayToward("run", 1, 0)</c> plays "run right". With 0, 0 it keeps looking to the same side.</summary>
    public void PlayToward(string animation, float x, float y, float? speed = null) =>
        Method("play_toward", animation, x, y, Engine.Options(("speed", speed)));
    /// <summary>Plays an animation on top of the current one. <paramref name="part"/> limits it to a part of the model.</summary>
    public void PlayOver(string animation, string part = null, float? fade = null, float? speed = null, bool? loop = null) =>
        Method("play_over", animation, Engine.Options(("part", part), ("fade", fade), ("speed", speed), ("loop", loop)));
    /// <summary>Lets a hand or foot of a model with Limbs hold on to a place in the world, until <see cref="LetGo"/>: <c>Reach("Hand right", place)</c>. <paramref name="strength"/> goes from 0 to 1, and <paramref name="fade"/> is how many seconds it takes.</summary>
    public void Reach(string part, Vector place, float? strength = null, float? fade = null) =>
        Method("reach", part, place, Engine.Options(("strength", strength), ("fade", fade)));
    /// <summary>Lets a hand or foot of a model with Limbs hold on to an object, and go along with it. <paramref name="at"/> says where on the object, in its own space.</summary>
    public void Reach(string part, Entity target, Vector? at = null, float? strength = null, float? fade = null) =>
        Method("reach", part, target, Engine.Options(("at", at), ("strength", strength), ("fade", fade)));
    /// <summary>Ends what Reach started, for one hand or foot or for all of them.</summary>
    public void LetGo(string part = null) => Method("let_go", part);
    /// <summary>Turns the head of a model with Limbs to a place in the world.</summary>
    public void Watch(Vector place) => Method("watch", place);
    /// <summary>Turns the head of a model with Limbs to an object. With null, it looks ahead again.</summary>
    public void Watch(Entity target) => Method("watch", target);

    /// <summary>Sits down on an object with Mount, such as a horse. The velocity that a script sets for the rider then moves the animal, until <see cref="GetOff"/>.</summary>
    public void Ride(Entity animal) => Method("ride", animal);
    /// <summary>Ends what <see cref="Ride"/> started, beside the animal.</summary>
    public void GetOff() => Method("get_off");

    /// <summary>Ends what <see cref="PlayOver"/> started.</summary>
    public void StopOver() => Method("stop_over");
    /// <summary>Sets a value that the rules in AnimationStates ask about.</summary>
    public void Animate(string value, float number) => Method("animate", value, number);
    /// <summary>Sets off the rules in AnimationStates that wait for this trigger.</summary>
    public void Trigger(string value) => Method("trigger", value);

    /// <summary>The script of this type on the object, or null: <c>other.Script&lt;Player&gt;()</c>.</summary>
    public T Script<T>() where T : class => Host.ScriptsOn<T>(this).FirstOrDefault();
    /// <summary>All scripts of the object that have this type, or are based on it.</summary>
    public T[] Scripts<T>() where T : class => Host.ScriptsOn<T>(this).ToArray();

    /// <summary>
    /// Calls a function in all scripts of the object that have it. Scripts in
    /// other languages are told a moment later.
    /// </summary>
    public void Send(string function, params object[] values) => Host.Send(this, function, values);

    public bool Equals(Entity other) => other is not null && Id == other.Id;
    public override bool Equals(object other) => Equals(other as Entity);
    public override int GetHashCode() => Id.GetHashCode();
    public static bool operator ==(Entity a, Entity b) => a is null ? b is null : a.Equals(b);
    public static bool operator !=(Entity a, Entity b) => !(a == b);
    public override string ToString() => Host.TryCall(Host.Kinds.Get, "name", out var name, this) ? name.Text : "(removed object)";
}
