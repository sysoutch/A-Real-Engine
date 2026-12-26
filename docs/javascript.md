# Scripting in JavaScript and TypeScript

JavaScript scripts do what [Lua scripts](scripting.md) do, and all languages can
be used in one game. `games/coin_rush_javascript` is a small game to look at: the
first level of Coin rush, with a simple menu.

They run on computers and in browsers. In a browser, the browser itself runs them. On a computer,
a small JavaScript engine inside the program does. There is nothing to install.

## A new game in JavaScript or TypeScript

Choose one of them under **Scripts** when you [make a project](projects.md#in-which-language).
Every game type comes with short scripts to read and change.

## A first script

Select an object in the editor, press **Add script**, then **New script…**, and
choose **JavaScript** or **TypeScript**.

![The window for a new script, with a name and the choice between Lua, JavaScript, TypeScript, C# and nodes](../website/img/docs/new-javascript.webp "A new script in JavaScript.")

```js
export default class Player extends Script {
	speed = 5; // can be changed in the inspector

	// Once, before the first update.
	start() {
		this.home = this.entity.position;
	}

	// Every frame. `dt` is the time since the last one, in seconds.
	update(dt) {
		const { entity } = this;
		entity.position = entity.position.plus(input.direction().times(this.speed * dt));
	}
}
```

- `this` belongs to one object. Keep your own values in it.
- `this.entity` is the object in the scene. It is there from `start` on, not yet
  in the fields at the top and in a constructor.
- Fields with a number, text, true/false or `vec(x, y, z)` appear in the
  inspector. Names that start with `_` or `#` do not.
- Everything of the engine is there without importing it.

## Names

All [script functions](script-api.md) exist, in the way names are written in
JavaScript:

| Lua | JavaScript |
| --- | --- |
| `input.key_pressed("space")` | `input.keyPressed("space")` |
| `entity:look_at(place)` | `entity.lookAt(place)` |
| `entity:script("health"):hurt(5)` | `other.script("health").hurt(5)`, or with its class: `other.script(Health)` |
| `entity:send("on_hit", 5)` | `other.send("onHit", 5)` |
| `entity:get("PointLight").intensity` | `entity.get("PointLight").intensity` |
| `spawn({ name = "Box" }, vec(0, 5, 0))` | `spawn({ name: "Box" }, vec(0, 5, 0))` |
| `nil` | `null` |

Settings of a function keep the names that the list shows, such as
`{ volume: 0.5 }`. So do the fields of components.

Functions that a script can have: `start`, `update`, `fixedUpdate`, `onTouch`,
`onLeave`, `onArrive`, `onClick`, `onChange`, `onToggle`, `onChoose`, `onType`, `onSubmit`,
`onClose` and `onAnimationEnd`. They are called
[when the ones in Lua are](scripting.md#when-functions-are-called).

`send` also reaches scripts in other languages, and the other way round. They
are told a moment later, at the latest in the next frame. `script(…)` only finds
JavaScript and TypeScript.

## Vectors

JavaScript cannot add vectors with `+`, so they have functions for it. Each
returns a new vector.

```js
const way = target.position.minus(this.entity.position);
this.entity.position = this.entity.position.plus(way.normalized().times(speed * dt));
```

`plus`, `minus`, `times` and `dividedBy` (with a number or a vector), `negated`,
`equals`, `length`, `normalized`, `dot`, `cross`, `distance`, `lerp`, `limited`
and `copy`. `a === b` only asks if both are the same vector in memory, so use
`a.equals(b)`.

Reading `entity.position` gives a copy, so change it as a whole:

```js
const place = this.entity.position;
place.y = 0;
this.entity.position = place;
```

## Waiting

```js
this.after(2, () => this.entity.destroy());
const blinking = this.every(0.5, () => print("blink"));
this.cancel(blinking);

this.task(function* () {
	print("three");
	yield 1; // seconds
	print("two");
	yield; // until the next frame
	this.entity.visible = false;
});

const from = this.entity.position;
this.tween(0.5, (part) => {
	this.entity.position = from.lerp(vec(0, 5, 0), part);
}, { ease: "bounce", done: () => print("there") });
```

`async`, `await`, promises and `setTimeout` cannot be used with the engine,
because it only listens while it runs a script. Use the functions above. (Pages for
[three.js](threejs.md) can wait with them.)

## Several files

```js
// scripts/game.js
export const game = { score: 0 };
export function addPoints(points) {
	game.score += points;
}

// scripts/coin.js
import { addPoints, game } from "./game.js";
```

- A file is looked for next to the one that imports it (`"./game.js"`), or in
  the project and its `scripts` folder (`"game"`).
- All scripts share one copy of each file. So a value that changes belongs into
  an object, as above. Importing a `let` by its name is an error.
- `import … from "three"` is built in: [games written for three.js](threejs.md)
  run in the engine.
- `import()` with brackets and other packages from npm do not work. A library that is
  one file with `export` and needs nothing from a browser or Node can be copied
  into the project.

## Saving

`save.write` keeps a value for the next time the game is played. `save.read`
gives it back, or `null` when there is none:

```js
const best = save.read("best") ?? 0;
if (points > best) save.write("best", points);
```

[Scripting](scripting.md#saving) says what can be saved, and where it goes.

## TypeScript

Files that end in `.ts` can be mixed with `.js`. Nothing has to be built: the
engine takes the types out when it loads the file, and does not check them. Your
code editor does that.

```ts
import type { Weapon } from "./weapons.ts";

export default class Enemy extends Script {
	health: number = 3;
	private weapon?: Weapon;

	onTouch(other: Entity): void {
		other.send("hurt", 1);
	}
}
```

What needs more than taking types out does not work, and the console says so:

| Instead of | Write |
| --- | --- |
| `enum Color { Red }` | `const Color = { Red: "red" } as const` |
| `constructor(private speed: number)` | A field, and set it in the constructor |
| `<Weapon>thing` | `thing as Weapon` |
| `namespace Tools { … }` | A file of its own |
| `import { Weapon }` for a type | `import type { Weapon }` or `import { type Weapon }` |

Decorators do not work either.

## Changing scripts while the game runs

Save the file, and the running game goes on with the new version at once.

- Objects keep their values, except `#private` ones, which start again. Names
  that start with `_` are kept and are not shown in the inspector either.
- Fields that nobody changed get the value of the new version.
- `after`, `every`, `task` and `tween` go on, with the functions of the old
  version until they are started again.
- Files that import the changed one are loaded again too. Values in
  such files outside of classes start again.
- If there is a mistake, the old version goes on.

## Mistakes

They are shown in the console with file and line. A script that fails rests on
that object until it is changed; everything else goes on. A wrong name of the
engine is a mistake as well, not `undefined`.

- On a computer, endless loops are stopped, and scripts cannot reach files or
  programs.
- **In a browser, an endless loop freezes the page**, and scripts can do
  whatever a page can. Only put projects on your website that you trust.
- A page with a `Content-Security-Policy` has to allow `'unsafe-eval'`, or the
  browser does not run scripts of a game.

## Code editors

The editor writes `.editor/real-engine.d.ts` into projects with JavaScript or
TypeScript, and `tsconfig.json` if there is none. Open the project's folder in
VS Code or another code editor, and it suggests the engine's functions and
explains them. The engine itself uses neither file. For mistakes in types to be
shown in `.js` files too, write `// @ts-check` at the top.
