# Scripting in C#

C# scripts do what [Lua scripts](scripting.md) do, and all languages can be
used in one game. `games/coin_rush_csharp` is a small game to look at: the first
level of Coin rush, with a simple menu.

C# runs on Windows and [in browsers](#in-browsers), also on phones. Linux and macOS are not
tested yet.

## What you need

The .NET SDK 10 or newer from <https://dotnet.microsoft.com/download>. Start the
editor again after installing it. Nothing else is downloaded.

## In browsers

[Export](projects.md#for-browsers) the game for browsers as any other. Players need nothing
but the browser, because a small .NET comes with the game. Only you need the .NET SDK.

- The game is about 3.5 MB larger to download than one without C#, if the website compresses
  files as most do. Games in Lua or [JavaScript](javascript.md) do not have that.
- It starts a little later, by less than a second on a fast computer.
- What C# scripts ask the engine for has to be copied from one memory to the other. That is
  quick enough for hundreds of objects that move in every frame. If a phone has too much
  to do, look up less in each `Update`, and keep what `Find` returned.
- A browser has no threads and no files of the computer. Keep things with `Save`
  instead, and use `After` for what comes later.

## A new game in C#

Choose **C#** under **Scripts** when you [make a project](projects.md#in-which-language). Every
game type comes with short C# scripts to read and change.

## A first script

Select an object in the editor, press **Add script**, then **New script…**, and
choose **C#**.

![The window for a new script, with a name and the choice between Lua, JavaScript, TypeScript, C# and nodes](../website/img/docs/new-csharp.webp "A new script in C#.")

```csharp
public class Player : Script
{
    public float speed = 5; // can be changed in the inspector
    Vector home;

    // Once, before the first update.
    public override void Start() => home = Entity.Position;

    // Every frame. `dt` is the time since the last one, in seconds.
    public override void Update(float dt)
    {
        Entity.Position += Input.Direction() * speed * dt;
    }
}
```

- The class has the name of its file: `scripts/BigEnemy.cs` needs a class
  `BigEnemy`. Other files can hold whatever the scripts share.
- `Entity` is the object in the scene.
- Public fields with a number, text, true/false or a `Vector` appear in the
  inspector.
- An object's place is set as a whole, or changed with `+=`.
  `Entity.Position.X = 5` is a mistake that the compiler finds.
- A class of your own named like one of the engine's, such as `Camera`, hides
  that one. The engine's is then still there as `RealEngine.Camera`.

## Names

All [script functions](script-api.md) exist with C# names:

| Lua | C# |
| --- | --- |
| `input.key_pressed("space")` | `Input.KeyPressed("space")` |
| `audio.play("coin", { volume = 0.5 })` | `Audio.Play("coin", volume: 0.5f)` |
| `find("Player")`, `spawn(…)`, `quit()` | `Find("Player")`, `Spawn(…)`, `Quit()` |
| `entity:look_at(place)` | `Entity.LookAt(place)` |
| `entity:script("health")` | `other.Script<Health>()` |
| `entity:send("hurt", 5)` | `other.Send("Hurt", 5)` |
| `entity:get("PointLight").intensity` | `Entity.GetComponent("PointLight")["intensity"].Number` |
| `entity:set("PointLight", { intensity = 5 })` | `Entity.SetComponent("PointLight", new { intensity = 5 })` |
| `print(…)` | `Print(…)` or `Console.WriteLine(…)` |

Functions that a script can have: `Start`, `Update`, `FixedUpdate`, `OnTouch`,
`OnLeave`, `OnArrive`, `OnClick`, `OnChange`, `OnToggle`, `OnChoose`, `OnType`, `OnSubmit`,
`OnClose`, `OnAnimationEnd` and `Reloaded`.

`Send` also reaches scripts in other languages, and the other way round. In Lua
`OnHit` is called `on_hit`, and in JavaScript `onHit`. They are told a moment
later, at the latest in the next frame.
`Script<T>()` only finds C# scripts. `Scripts<T>()` gives all of an object that have a type
or are based on it: the presets have a class `View` for all cameras, so that other scripts
can turn them on and off.

Functions that a game adds [in Rust](rust.md) are called by name:
`Call("game.add_score", 5)`.

## Waiting

```csharp
After(2, () => Entity.Destroy());
var blinking = Every(0.5f, () => Print("blink"));
blinking.Cancel();

Run(Countdown());
IEnumerator Countdown()
{
    Print("three");
    yield return 1f;   // seconds
    Print("two");
    yield return null; // until the next frame
}

Tween(0.5f, part => Entity.Position = from.Lerp(to, part), ease: "bounce");
```

## Saving

`Save.Write("best", points)` keeps a value for the next time the game is played.
`Save.Read("best")` gives it back, and its `IsNil` says that there is none:

```csharp
var best = Save.Read("best");
float most = best.IsNil ? 0 : best.Number;
```

[Scripting](scripting.md#saving) says what can be saved, and where it goes.

## Changing scripts while the game runs

Save the file. The scripts are compiled in the background, and the game goes on
with the new version a moment later. Objects and `static` fields keep their
values.

- Fields that nobody changed get the value of the new version.
- `After`, `Every`, `Run` and `Tween` end, because they belong to the old
  version. Start them again in `Reloaded()`.
- If there is a mistake, the old version goes on.

## Mistakes

They are shown in the console with file and line. A script that fails rests on
that object until it is changed; everything else goes on.

![The console names the C# file, the line and what the compiler found](../website/img/docs/mistake-csharp.webp "A mistake that the compiler found.")

- **An endless loop freezes the program**, and a function that calls itself
  forever ends it, both also in the editor. Unlike in Lua, that cannot be stopped.
- **C# can do whatever a program can**, such as deleting files. Only play or edit
  projects from people you trust. Lua and JavaScript cannot do that.
- The engine can only be used while it runs a script, not from other threads.

## Scripts from your other projects

If a script begins with `using UnityEngine;`, leave it as it is and put it into `scripts`. The
engine has classes of its own under these names, so most of them run without a change, and
nothing has to be installed. If a script needs something that is missing, the console names the line and
what to write instead. Fields for objects and prefabs take a name as text, and Z counts the
other way round than in the editor.

For new scripts, use the engine's own functions, as in the rest of this guide. A Real Engine has no
connection to Unity Technologies.

## Code editors

The editor writes `Scripts.csproj` into the project. Open the project's folder in
Visual Studio, Rider or VS Code, and it suggests the engine's functions. The
engine does not use this file, and does not use NuGet packages.
