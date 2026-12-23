# User interfaces

Text, pictures, buttons and bars on the screen. They are objects in a scene like
all others, made with **Create > Interface** and arranged in the **Game** tab:
click to select, drag to move, hold Ctrl for steps of 10.
`games/coin_rush` has a score, menus, a choice of levels, settings, and a stick for
fingers to look at.

[![The menu of Coin rush: a selection moves over its buttons, a slider changes, and the game starts](../website/clips/docs/menu.webp "The menu of Coin rush, used with the arrow keys only.")](../website/clips/docs/menu.mp4)

![The Create menu of the editor with the parts of an interface](../website/img/docs/create.webp "The parts in the Create menu.")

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

![The Game tab with a selected button of the interface and its settings](../website/img/docs/editor.webp "A button in the Game tab. Drag it to move it.")

## What it shows

- **UiPanel**: a box or a picture. Slice keeps that many pixels at the edges of
  an image from being stretched, for frames.
- **UiText**: lines break where the element ends if it has a width. All
  languages work that the font has letters for. Import `.ttf` or `.otf` files to
  use other fonts. The engine brings one in which all letters are equally wide:
  write `monospace` as the font. `colors` and `palette` give single letters their own
  color, see [Worlds made of letters](2d.md#worlds-made-of-letters).
- **UiIcon**: one of 1500 icons, alone or in front of the element's UiText. Press
  its name in the inspector to search for one, or look at
  [phosphoricons.com](https://phosphoricons.com). **Filled** is easier to see on
  top of a game, and so is an **Outline**.

![A list of icons with a search field next to the settings of a button](../website/img/icon-picker.webp "Searching for an icon.")

- **UiBar**: health, progress, or a slider that players can move.
- **UiButton**: makes an element clickable. A normal button also has a UiPanel
  and a UiText.
- **UiList**: puts what is inside below or beside each other, in the order of
  the hierarchy.

## Control

Mouse and touch work by themselves. With the arrow keys, the control pad or the
left stick, players choose a button or slider, and Enter, Space or the lower
gamepad button (A) presses it. Turn off **Keyboard** for buttons that are on
screen while the game goes on, so that these keys only control the game.

Interfaces also work while the game is stopped with `time.set_speed(0)`.

## Scripts

A script hears about its own element and everything inside, so one script can
take care of a whole menu. See [scripting](scripting.md).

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
