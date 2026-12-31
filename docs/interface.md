# User interfaces

Text, pictures, buttons and bars on the screen. They are objects in a scene like
all others, made with **Create > Interface** and arranged in the **Game** tab
or in the **Scene** tab: click to select, drag to move, hold Ctrl for steps of 10.

In a 2D scene, the Scene tab shows the interface in a frame: that is the screen of
your players. In a 3D scene it lies over the view when you turn it on with the
button **Show the interface of the game** above the scene.

`games/coin_rush` has a score, menus, a choice of levels, settings, and a stick for
fingers to look at.

[![The menu of Coin rush: a selection moves over its buttons, a slider changes, and the game starts](https://arealengine.com/clips/docs/menu.webp "The menu of Coin rush, used with the arrow keys only.")](https://arealengine.com/clips/docs/menu.mp4)

![The Create menu of the editor with the parts of an interface](https://arealengine.com/img/docs/create.webp "The parts in the Create menu.")

## Ready-made parts

The **Interface** tab next to the assets has finished buttons, switches, text
fields, windows and whole menus. Click one to add it, or drag it to its place in the
Game tab. They are also in **Create > Interface**. If a list is selected, a new part
goes into it.

![The Interface tab of the editor below the scene, with a picture of every part](https://arealengine.com/img/docs/parts.webp "The Interface tab. Click a part to add it.")

| Group | Parts |
| --- | --- |
| Buttons | Main, normal, outlined, plain, danger, big, small and icon button |
| Settings | Switch, checkbox, options, slider, choice list, stepper, text field, search field, tabs |
| Show | Title, label, progress bar, health bar, hint |
| Boxes | Panel, scroll list, window, dialog |
| Screens | Main menu, pause menu, settings window |

Each part is made of normal objects. Open it in the hierarchy, and change, move or
delete whatever is inside. Nothing links it to the original. To use your own version
again, make a prefab of it.

All of them work with the mouse, fingers, the keyboard and a gamepad, and look
different when they are hovered, pressed, chosen with keys or disabled.
`games/interface_parts` shows every part in every state and theme.

## Themes

A theme has the colors, corners, lines and fonts of all parts. Press **Theme** in the
Interface tab to choose one of six: Midnight, Daylight, Candy, Terminal, Parchment
or Contrast. The colors, corners, fonts and the speed of movements below them can be
changed, and the whole game follows at once.

![The same parts in different themes, from a dark blue to a green terminal and yellow on black](https://arealengine.com/img/docs/themes.webp "The themes. Every game can change them.")

- **UiStyle** makes any element follow the theme. **Look** says as what: `Primary`
  is the button most players want, `Panel` a box, `Note` a text that matters less.
  Turn off **Colors**, **Corners** or **Font** to use those of the element's
  UiPanel and UiText instead.
- **UiTheme** on an object gives it and everything inside a theme of its own.
- Interfaces without a UiStyle never change with the theme.
- A script changes it while the game runs: `ui.theme("Candy")`, or only a part
  with `ui.theme(nil, { corner = 20 })`.

## Sizes

Lengths are in units. The shorter side of the screen always has 720 of them, so
an interface looks the same on a phone and on a large monitor.

## UiElement: where it is

| Field | Meaning |
| --- | --- |
| Anchor | The corner, edge or middle of the surrounding area it sticks to |
| Position | How far from there, to the right and down |
| Size | 0 makes it as large as its content |
| Fill | Adds a part of the surrounding size. `1, 1` fills everything |
| Padding | Empty space inside its edges |
| Visible, Opacity | Also apply to everything inside |
| Order | Higher numbers are on top, and come later in lists |
| Follow | Stays at the object in the world that it belongs to, for names and health bars |

The surrounding area is the screen, or the element it is inside of in the
hierarchy.

![The Game tab with a selected button of the interface and its settings](https://arealengine.com/img/docs/editor.webp "A button in the Game tab. Drag it to move it.")

## What it shows

- **UiPanel**: a box or a picture. Slice keeps that many pixels at the edges of
  an image from being stretched, for frames.
- **UiText**: lines break where the element ends if it has a width. All
  languages work that the font has letters for. Import `.ttf` or `.otf` files to
  use other fonts. The engine brings one in which all letters are equally wide:
  write `monospace` as the font. `colors` and `palette` give single letters their own
  color, see [Worlds made of letters](2d.md#worlds-made-of-letters).
- **UiIcon**: an icon of the large set that comes with the engine, alone or in front of the element's UiText. Press
  its name in the inspector to search for one, or look at
  [phosphoricons.com](https://phosphoricons.com). **Filled** is easier to see on
  top of a game, and so is an **Outline**.

![A list of icons with a search field next to the settings of a button](https://arealengine.com/img/icon-picker.webp "Searching for an icon.")

- **UiBar**: health, progress, or a slider that players can move.
- **UiButton**: makes an element clickable. A normal button also has a UiPanel
  and a UiText.
- **UiList**: puts what is inside below or beside each other, in the order of
  the hierarchy. **Wrap** starts a new row where there is no more room to the
  right, so that the same list fits a wide screen and a phone.

## What it does

The ready-made parts use these. They can be added to any element.

- **UiToggle**: is on or off, and changes when it is pressed. With **One of many**,
  it turns off the others next to it, as tabs do. **Shows** is the name of an
  object that is only there while it is on, such as the page of a tab.
- **UiChoice**: one of several texts, in a list that opens or with an arrow on each
  side.
- **UiField**: players write in it. **Kind** is `Text`, `Number` or `Secret`, which
  shows dots, and **Longest** is the most letters it takes. It has one line.
- **UiScroll**: shows a part of what is inside, and moves it with the wheel, a
  finger, the bar, Page up and Page down, or the right stick. Give it a size, and a
  UiList for its rows.
- **UiWindow**: opens on top of the rest. **Blocks** keeps players from using what is
  behind it, **Escape** lets Escape and B close it, and **Moves** lets the mouse drag
  it.
- **UiOpen**: a button with it shows or hides the object with the name in **Opens**,
  and **Closes** closes the window it is in. Menus work without a script that way.
- **UiFade**: fades an element in and out when **Visible** changes, and lets it come
  from a little away.
- **UiHint**: explains the element in a small bubble, when the mouse rests on it, keys
  chose it or a finger stays on it.

A button that is not **Enabled** is pale and cannot be pressed.

## Control

Mouse and touch work by themselves. With the arrow keys, the control pad or the
left stick, players choose a button or slider, and Enter, Space or the lower
gamepad button (A) presses it. Turn off **Keyboard** for buttons that are on
screen while the game goes on, so that these keys only control the game.

Tab goes to the next one and Shift+Tab back, the shoulder buttons (LB and RB) change
tabs, and Escape or B closes the window in front. While a window blocks what is behind
it, keys stay inside of it.

These keys and buttons are the actions of the map **Interface** in the tab [Input](input.md), where you can change them.
While a window is open, the actions of the game rest. If the camera holds the mouse, as in games seen through
the player's eyes, the mouse is free as long as a window with **Blocks** is open, and goes back to the camera afterwards.

In a text field, arrows, Home and End, Shift to select, Ctrl+A, C, X and V and double
clicks work as in other programs. Enter ends writing. In a browser on a phone, the
phone's keyboard opens. With a gamepad, up and down change the letter and right goes
on to the next.

Interfaces also work while the game is stopped with `time.set_speed(0)`.

## Scripts

A script hears about its own element and everything inside, so one script can
take care of a whole menu. See [scripting](scripting.md).

```lua
function Settings:on_toggle(part, on)
    if part.name == "Mute" then audio.set_volume("music", on and 0 or 1) end
end

function Settings:on_choose(part, index, text)
    print(part.name .. " is now " .. text)
end

function Settings:on_submit(field, text)
    self.player = text
end
```

`part.on`, `part.choice` (counted from 0), `part.scroll`, `field.text` and
`field.writing` can be read and set, and `part:fade(0)` lets something disappear.
`spawn("ui dialog")` makes a ready-made part: `ui ` and its name in small letters.

`find("Heart").icon = "heart-break"` shows another icon, and `""` shows none. In C#,
it is `Find("Heart").Icon`.

`find("Jump").held` says whether the mouse or a finger holds a button or slider
down right now, which is what buttons on a touch screen need. In C#, it is
`Find("Jump").Held`. Several fingers can hold a button each. A finger that came
down on the interface does not act as the mouse, so the next one on the game
does: `input.mouse("left")` and `input.cursor()` follow that one, and
`input.dragged()` says how far it was dragged, for looking around.

`find("Stick").held_at` says where on the button the finger is: X to the right and
Y up, with 1 at the edges, and `nil` when nothing holds it. That makes a round
button a stick to walk with:

```lua
local at = find("Stick").held_at
local walk = at and at:limited(1) or vec()
```

`find("Slot 1").held_over` is the button that the mouse or the finger is on while it still holds this one, for things
that players pull from one slot into another. `find("Slot 1").focused` says whether arrow keys or a gamepad chose it.

`ui.size()` is the size of the screen in units. Its shorter side always has 720, so
`ui.size().x < ui.size().y` is a phone held upright, and a script can put a menu
below the game instead of beside it. `scripts/interface.lua` in `games/coin_rush`
does all of this. In C#, they are `Find("Stick").HeldAt` and `Ui.Size()`.

## Icons in your own games

The icons are from Phosphor and free to use, also in games that you sell. Their
license (MIT) asks you to include its text, for example in the credits. It is in
`crates/real_ui/icons/LICENSE.txt`.

## From Rust

```rust
let menu = (UiElement::default(), UiPanel::default(), UiList::default());
let menu = world.spawn(menu).id();
world.spawn((UiText::new("Play", 30.0), UiButton::default(), ChildOf(menu)));

fn play(state: Res<UiState>) {
    for event in &state.events {
        if let UiEvent::Clicked(button) = event { /* ... */ }
    }
}
```
