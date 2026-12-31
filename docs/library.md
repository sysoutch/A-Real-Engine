# The library

Free things for your game, right in the editor: doors that wait for their key, chests, a gun that melts rock,
trees, figures, cars, fire, materials, sounds and music. Everything in it may be used in
games that you give away or sell, in every country. The tab is in all versions after 0.5.0.

![The editor with the Library tab and a camp made from it](https://arealengine.com/img/docs/library.webp "Everything on this island comes from the library")

## Put something into your game

1. Open the **Library** tab, next to **Assets**. The list is fetched when you open it, never before.
2. Choose a shelf, or search: `winter`, `trap`, `gold`. **Models** has things, nature, figures and vehicles.
3. Double-click a picture, or drag it to its place in the scene.

One click on a picture shows more about it: what it does, who made it, its license and its files.
The triangle switches all pictures to low poly, to see how things look in that style. Sounds and
songs have a play button.

A thing brings everything it needs along. The locked door comes with its key, its script and
its sounds. Materials, sounds and songs go into the project only, for you to use where you like:
the button with the clipboard copies the name that a script needs.

```lua
audio.play("library/gem-sound/gem.wav")
```

## Ready to play

These work as soon as they are in the scene. They look for an object with the name `Player`;
all presets have one. Another name can be set in the Inspector, below **Scripts**.

![A camp with a door, a chest, a fire and people](https://arealengine.com/img/docs/library-camp.webp "The door stays shut until somebody takes the key")

| Thing | What it does | Good to know |
| --- | --- | --- |
| Locked door | Opens for the player | Stays shut while an object with the name in `key` is in the scene |
| Key, coin | Are gone when the player takes them | A text of the interface with the name `Coins` counts the coins |
| Treasure chest | Opens, and coins come out | Any other prefab can be in it |
| Moving platform, lift | Go back and forth | `way` says how far, `ahead` lets several take turns |
| Crumbling stone | Falls when somebody steps on it, and comes back | |
| Spring cushion | Throws up whoever steps on it | |
| Spike trap | Comes out of the ground and goes back in | Calls `hurt(damage)` in the scripts of whoever it hits |
| Checkpoint | Lights up, and brings back who fell | |
| Portal | Leads to another object or scene | Give `to` or `scene` a name |

## Systems

Whole features of a game, made of several files that work together. More of them will follow.

### Melt Gun

A gun on a stand, with rocks to try it on. Walk to the stand to take the gun. Rock that it hits glows,
runs down and gets holes that one can see and walk through.

| To do | Mouse and keys | Gamepad | Fingers |
| --- | --- | --- | --- |
| Fire | Left button | Right trigger | The round button |
| Choose heat beam, laser, plasma or thermite | `1` to `4`, or `Q` for the next | `Y` | Touch its picture |

- It works in games that look through the player's eyes and in those that see the player from behind or
  above, and changes when the view does. Seen from above, it shoots where the mouse is.
- Give your own rocks and walls the component **Meltable**, and they melt too.
- To start with the gun in the hand, put `gun.prefab.ron` from the folder `library/melt-gun` into the scene
  instead of the stand.
- In the Inspector of the gun, below **Scripts**, choose what it starts with and whether it shows its crosshair and buttons.

- All of it is made of scripts, models and sounds in the folder `library/melt-gun`, so you can change how it
  shoots, sounds and looks. `weapon.prefab.ron` is only the gun, for turrets and enemies.

[Rock that melts](melting.md) tells more about it.

### Inventory

A window with slots for what the player finds, and a quick bar at the bottom of the screen. A few things lie around it to
try it out: walk over them to pick them up. Delete them when you have your own.

| To do | Mouse and keys | Gamepad | Fingers |
| --- | --- | --- | --- |
| Open and close the window | `I` | Press the right stick, B closes too | The button with the backpack |
| Use something from the quick bar | `1` to `6`, or click it | LB and RB choose, B uses it | Touch it |
| Move a stack | Pull it, or click it and then an empty slot | A on both slots | Pull it, or touch it and then an empty slot |
| Use, split or drop what the mouse is on | `F`, `X` (or right button), `Q` | Y, X, RT | Touch it, then a button on the side |
| Put a stack into the quick bar | `1` to `6` while the mouse is on it | A on both slots | Pull it there |

**Items are data, not code.** Open `items.prefab.ron` in the folder `library/inventory`. Each object in it is an item, and its
name is the name of the item. Copy one and change its fields below **Scripts** in the Inspector:

| Field | What it is |
| --- | --- |
| `about` | A line about it |
| `icon`, `color` | One of the [Phosphor icons](https://phosphoricons.com), and its color |
| `most` | How many fit into one slot, the size of a stack |
| `does`, `amount` | The function that **Use** calls in the scripts of the player, and what it gets |
| `used_up` | Whether one is gone after each use |
| `pickup` | The prefab that lies on the ground |

For something to find, put one of the pickups into the scene, or give any prefab the script `pickup.lua` with the `item` and
the `count`. What does not fit into the inventory stays on the ground.

The scripts of the object `Player` hear what happens. These functions are all optional:

```lua
function Player:heal(amount, item) end          -- what the item names in `does`
function Player:on_inventory(item, count) end   -- there are now so many of it
function Player:on_hold_item(item) end          -- chosen in the quick bar, "" for nothing
```

Other scripts give, take and count things:

```lua
local bag = find("Inventory"):script("inventory")
bag:add("Bread", 2)                  -- gives how many had no room
if bag:remove("Old key", 1) then     -- all of them or none
	open_the_door()
end
```

- **Saving** is off until you give `save_as` a name, such as `inventory`. Then the game keeps what is in the slots, what was already
  picked up and what the player dropped. `bag:clear()` forgets all of it, for a new game.
- `slots` and `quick` say how many slots there are, with those of the quick bar. `who` is the object that owns it.
- In a 2D game, things on the ground show their icon instead of a model.
- For **TypeScript**, put `inventory-typescript.prefab.ron` into the scene instead. It does the same with `inventory.ts`, whose field for
  saving is `saveAs`.
- From **C#**, use it with messages: `Find("Inventory").Send("Add", "Bread", 2)`. Your player hears `OnInventory(string item, int count)`,
  `OnHoldItem(string item)` and the functions of the items. The library brings no C# files, because C# can reach
  everything on a computer. The same inventory written in C# is in the
  [repository of the engine](https://github.com/sysoutch/A-Real-Engine/tree/main/games/tools/library/inventory/csharp): copy both files into `scripts`, and choose
  `Inventory.cs` for the object.
- The window is made of the engine's ready-made parts and follows the theme of your game. Change `screen.prefab.ron` and `slot.prefab.ron`
  to give it another look, but keep the names of their objects.

## What is yours

The files are copied into the folder `library` of your project, one folder for each thing.
Change them as you like. Adding the same thing again uses the files that are there, and never
replaces what you changed. **Undo** takes the object out of the scene; the files stay.

What you have seen once stays on the computer, so it can be added without a connection too.

## Licenses

Models, materials, sounds and music are [CC0](https://creativecommons.org/publicdomain/zero/1.0/):
use them for anything, without naming anybody. Scripts and shaders are under the MIT license.
Should an entry ever ask for more, its details say so.

The editor remembers what came from where. An exported game gets a file `library-credits.txt` with the
names, so you never have to collect them.

## On the website

The same things are on [the page of the library](https://arealengine.com/library/), where they can be
searched, heard and downloaded as a ZIP file. On Windows, **Open in A Real Engine** shows a thing in the
Library tab of the project that is open. If none is, open or make one, and it shows there. Nothing is
added before you say so. The files themselves are in a
[repository of their own](https://github.com/sysoutch/A-Real-Engine-Assets).

An [assistant](assistant.md) uses the library as well: ask for "a camp by the lake with a locked
door", and it looks for the parts and puts them in.
