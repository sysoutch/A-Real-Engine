// The inventory of the player: a window with slots, and a quick bar at the bottom of the screen.
// What items there are is in items.prefab.ron. bag.ts keeps what is in the slots.
//
// Other scripts can use it, slots are counted from 1 and the quick bar has the first ones:
//   const bag = find("Inventory").script("inventory");
//   bag.add("Bread", 2)      gives how many had no room
//   bag.remove("Key", 1)     gives whether there were enough
//   bag.count("Coin"), bag.use(slot), bag.drop(slot, count), bag.move(from, to), bag.split(slot),
//   bag.open(), bag.close(), bag.save(), bag.load() and bag.clear()
// In another language, send the same: find("Inventory"):send("add", "Bread", 2).
//
// The scripts of the player can have these functions:
//   onInventory(item, count)   there are now so many of an item
//   onHoldItem(item)           the chosen slot of the quick bar has this now, or "" for nothing
//   and what the items name in `does`, such as heal(amount, item)
import { Bag, type Kept, type Stack } from "./bag.ts";

type Item = {
	about: string; icon: string; color: Vector; most: number; does: string; amount: number; used_up: boolean; pickup: string;
};
type Look = { icon: string; color: Vector };
// What the player took of something that lies in the scene.
type Left = { id: string; count: number };
// What the player dropped.
type Lying = { id: string; scene: string; item: string; count: number; place: Vector };

const HOME = "library/inventory/";
// What an item is if its object does not say so. The same as in item.lua.
const USUAL: Item = {
	about: "", icon: "package", color: vec(0.3, 0.3, 0.3), most: 10, does: "", amount: 1, used_up: true,
	pickup: HOME + "pickup.prefab.ron",
};
// What is shown while nothing is chosen.
const NOTHING: Look = { icon: "backpack", color: vec(0.3, 0.3, 0.3) };
// In the window, for the slot under the mouse or the one that keys chose.
type Control = { key: Key; pad: PadButton };
const USE: Control = { key: "f", pad: "y" };
const SPLIT: Control = { key: "x", pad: "x" };
const DROP: Control = { key: "q", pad: "right trigger" };

// Sizes, in units of the interface. The slots are those of slot.prefab.ron.
const SLOT = 72, GAP = 10, EDGE = 10, COLUMNS = 6;
const MOST_ROWS = 3; // the others are reached by scrolling
const PADDING = vec(28, 24), HEAD = 64, SPACE = 24;
const LINE = 27, HELP = 32; // a line of text, and the row of keys
const DETAILS = vec(280, 437), LOW = 309; // low if its buttons are beside each other
const BUTTON = 52, BETWEEN = 12, INSIDE = 20; // the buttons there
const SMALL = 60, SMALL_ICON = 28; // a slot of the quick bar on the screen
const LIFTED = vec(-22, -84); // what a finger pulls is seen above it, not below it
const ABOVE_FINGERS = 260; // on a phone held upright, the buttons for fingers are below
const DROP_AHEAD = 1.2, DROP_DEPTH = 4;
const NOTE_SECONDS = 1.6;

// The part with this name, somewhere inside.
function findIn(object: Entity, name: string): Entity | null {
	for (const child of object.children) {
		const found = child.name === name ? child : findIn(child, name);
		if (found) return found;
	}
	return null;
}

const part = (object: Entity, name: string): Entity => findIn(object, name)!;
const asked = (what: Control): boolean => input.keyPressed(what.key) || input.padPressed(what.pad);
// Where the mouse is, in units of the interface.
const onScreen = (): Vector => input.cursor().times(ui.size().x / Math.max(1, camera.pixels().x));
// How far the mouse or a finger that holds a slot is from its middle. A finger on a button does not
// move the cursor.
const way = (cell: Entity): Vector => {
	const at = cell.heldAt ?? vec(0, 0);
	return vec(at.x, -at.y).times(SLOT / 2);
};
const digit = (slot: number): Key => String(slot) as Key;
const high = (rows: number): number => (rows > 0 ? rows * SLOT + (rows - 1) * GAP + 2 * EDGE : 0);

export default class Inventory extends Script {
	who = "Player"; // whose it is
	slots = 24; // with those of the quick bar
	quick = 6; // slots in the quick bar, at most 9
	items = "library/inventory/items.prefab.ron"; // what there is
	key = "i"; // opens and closes the window
	padOpen = "right stick"; // the same on a gamepad: press the stick
	padUse = "b"; // uses what is chosen in the quick bar. The shoulder buttons choose
	saveAs = ""; // a name, such as inventory, keeps everything for the next time
	volume = 0.6; // of its sounds

	private _bag: Bag | null = null;
	private _known = new Map<string, Item>();
	private _told = new Map<string, number>(); // how many of each item the player heard of last
	private _held = "";
	private _quickNow = 1;
	private _left: Left[] = [];
	private _lying: Lying[] = [];
	private _nextId = 1;

	private _parts: Record<string, Entity> = {};
	private _cells: Entity[] = [];
	private _small: Entity[] = [];
	private _number = new Map<Entity, number>();
	private _shown = new Map<Entity, string>();
	private _chosen: number | null = null;
	private _pointed: number | null = null;
	private _pulled: number | null = null;
	private _middle = vec(0, 0); // of the slot that is pulled, in units of the interface
	private _target: number | null = null; // where it would go
	private _keys: Entity[] = []; // the signs with a key on them
	private _device = "";
	private _over = new Set<number>();
	private _wasOpen = false;
	private _dirty = false;
	private _unsaved = false;
	private _fading: Task | null = null;
	private _size = vec();
	private _fingers = false;

	// ---------------------------------------------------------------- start

	start(): void {
		this.bag();
	}

	// Others may ask before this script has started.
	bag(): Bag {
		if (this._bag) return this._bag;
		this.quick = Math.max(0, Math.min(9, this.quick, this.slots));
		this.readItems();
		const bag = new Bag(this.slots, (item) => this._known.get(item)?.most ?? 0);
		this._bag = bag;
		this.build();
		this.load();
		return bag;
	}

	// Each object of the prefab is an item, with its fields below Scripts.
	private readItems(): void {
		const shelf = spawn(this.items);
		for (const object of shelf.children) {
			const item: Record<string, unknown> = { ...USUAL };
			for (const script of object.get("Scripts") ?? []) {
				for (const field of Object.keys(script.values)) item[field] = script.values[field].value;
			}
			item.most = Math.max(1, Math.floor(item.most as number));
			this._known.set(object.name, item as Item);
		}
		shelf.destroy();
	}

	private build(): void {
		const screen = spawn(HOME + "screen.prefab.ron");
		screen.parent = this.entity; // goes when the inventory goes
		const names = [
			"Window", "Bar", "Bar slots", "Note", "Pulled", "Slots", "Quick title", "Quick slots", "Help", "Content", "Left",
			"Details", "Item picture", "Item name", "About", "Actions", "Use", "Split", "Drop",
		];
		for (const name of names) this._parts[name] = part(screen, name);
		const { Slots: grid, "Quick slots": quick } = this._parts;
		for (let slot = 1; slot <= this.slots; slot++) {
			this._cells.push(this.cell(slot, slot <= this.quick ? quick : grid));
		}
		for (let slot = 1; slot <= this.quick; slot++) {
			const cell = this.cell(slot, this._parts["Bar slots"]);
			cell.set("UiElement", { size: vec(SMALL, SMALL) });
			part(cell, "Picture").set("UiIcon", { size: SMALL_ICON });
			// Keys and gamepads control the game while the window is closed.
			cell.set("UiButton", { keyboard: false });
			this._small.push(cell);
		}
		const key = part(part(screen, "Open"), "Key");
		key.text = this.key.toUpperCase();
		this._keys.push(key);
		this._parts["Quick title"].visible = this.quick > 0;
		quick.visible = this.quick > 0;
		grid.visible = this.slots > this.quick;
	}

	private cell(slot: number, parent: Entity): Entity {
		const cell = spawn(HOME + "slot.prefab.ron");
		cell.parent = parent;
		this._number.set(cell, slot);
		const key = part(cell, "Key");
		key.text = slot <= this.quick ? String(slot) : "";
		this._keys.push(key);
		return cell;
	}

	// ---------------------------------------------------- for other scripts

	add(item: string, count: number = 1): number {
		const bag = this.bag();
		const wanted = Math.floor(count);
		if (!this._known.has(item)) {
			print(`There is no item \`${item}\` in ${this.items}`);
			return wanted;
		}
		const left = bag.add(item, wanted);
		if (left < wanted) this.changed();
		return left;
	}

	remove(item: string, count: number = 1): boolean {
		const done = this.bag().remove(item, Math.floor(count));
		if (done) this.changed();
		return done;
	}

	count(item: string): number {
		return this.bag().count(item);
	}

	move(from: number, to: number): boolean {
		const done = this.bag().move(from, to);
		if (done) this.changed();
		return done;
	}

	// Puts half of a stack into an empty slot.
	split(slot: number): number | null {
		const bag = this.bag();
		const to = bag.split(slot);
		if (to) this.changed();
		else if ((bag.at(slot)?.count ?? 0) > 1) this.say("There is no empty slot");
		return to;
	}

	// Calls what the item does in the scripts of the player. Gives whether it does anything.
	use(slot: number): boolean {
		const name = this.bag().at(slot)?.item;
		const item = name && this._known.get(name);
		const player = find(this.who);
		if (!item || item.does === "" || !player) return false;
		if (item.used_up) this.bag().take(slot, 1);
		this.changed();
		this.sound("use");
		player.send(item.does, item.amount, name);
		return true;
	}

	// Puts things on the ground in front of the player: so many of a slot, or all of it.
	drop(slot: number, count?: number): boolean {
		const stack = this.bag().at(slot);
		const player = find(this.who);
		if (!stack || !player) return false;
		const item = stack.item;
		const dropped = this.bag().take(slot, Math.floor(count ?? stack.count));
		if (dropped === 0) return false;
		const one = { id: `dropped ${this._nextId}`, scene: scene.name(), item, count: dropped, place: this.ground(player) };
		this._nextId += 1;
		this._lying.push(one);
		this.lay(one);
		this.changed();
		this.sound("drop");
		return true;
	}

	open(): void {
		this.bag();
		if (this.isOpen()) return;
		this._parts.Window.visible = true;
		this._chosen = this._pulled = null;
		this._dirty = true;
	}

	close(): void {
		this.bag();
		if (!this.isOpen()) return;
		this._parts.Window.visible = false;
		this.closed();
	}

	toggle(): void {
		this.bag();
		if (this.isOpen()) this.close();
		else this.open();
	}

	isOpen(): boolean {
		return this._parts.Window.visible;
	}

	// Forgets everything, also what was saved, for a new game.
	clear(): void {
		this.bag().empty();
		this._left = [];
		this._lying = [];
		this.changed();
	}

	save(): void {
		const slots = this.bag().pack();
		if (this.saveAs !== "") {
			save.write(this.saveAs, { slots, left: this._left, lying: this._lying, next_id: this._nextId });
		}
		this._unsaved = false;
	}

	// Back to what was saved last, if anything was.
	load(): void {
		const bag = this.bag();
		const saved = this.saveAs !== "" ? save.read(this.saveAs) : null;
		if (saved) {
			// A list without anything in it comes back as an empty object.
			const list = <T,>(from: T[]): T[] => (Array.isArray(from) ? from : []);
			bag.unpack(list<Kept>(saved.slots));
			this._left = list<Left>(saved.left);
			this._lying = list<Lying>(saved.lying);
			this._nextId = saved.next_id;
			for (const one of this._lying) {
				if (one.scene === scene.name() && !find(one.id)) this.lay(one);
			}
		}
		this.changed();
		this._unsaved = false;
	}

	// --------------------------------------------- what lies on the ground

	// A pickup came into the scene. Tells it what the player took of it in a saved game.
	found(pickup: Entity, id: string): void {
		this.bag();
		const one = this._left.find((one) => one.id === id);
		if (one) pickup.send("keep", one.count);
	}

	// The player stands at a pickup.
	offer(pickup: Entity, id: string, item: string, count: number): void {
		const left = this.add(item, count);
		if (left < count) {
			this.say(`+${count - left}  ${item}`);
			this.sound("taken");
			this.remember(id, left);
		} else {
			this.say("The inventory is full");
		}
		pickup.send("keep", left);
	}

	private remember(id: string, left: number): void {
		const lying = this._lying.find((one) => one.id === id);
		const known = lying ?? this._left.find((one) => one.id === id);
		if (known) known.count = left;
		else this._left.push({ id, count: left });
		if (lying && left === 0) this._lying = this._lying.filter((one) => one !== lying);
		this._unsaved = true;
	}

	private lay(one: Lying): void {
		const item = this._known.get(one.item);
		if (!item) return; // the game no longer has it
		const pickup = spawn(this.isFlat() ? USUAL.pickup : item.pickup, one.place);
		pickup.name = one.id;
		pickup.send("dropped", one.id, one.item, one.count);
	}

	private isFlat(): boolean {
		return find(this.who)?.get("Dimension") === "D2";
	}

	// Where something lands that the player drops.
	private ground(player: Entity): Vector {
		let at = player.worldPosition;
		if (this.isFlat()) return at;
		const ahead = vec(player.forward.x, 0, player.forward.z).normalized();
		if (!physics.raycast(at, ahead, DROP_AHEAD, player)) at = at.plus(ahead.times(DROP_AHEAD));
		return physics.raycast(at, vec(0, -1, 0), DROP_DEPTH, player)?.point ?? at;
	}

	// A pickup in 2D asks for the icon of its item.
	nameSign(sign: Entity, item: string): void {
		this.bag();
		this.draw(sign, this._known.get(item) ?? USUAL);
	}

	// ------------------------------------------------------- every picture

	update(dt: number): void {
		this.fit();
		this.lookAtDevice();
		const isOpen = this.isOpen();
		if (this._wasOpen && !isOpen) this.closed(); // with Escape, B or the button in the corner
		this._wasOpen = isOpen;
		if (input.keyPressed(this.key as Key) || input.padPressed(this.padOpen as PadButton)) {
			if (isOpen || dt > 0) this.toggle();
		} else if (isOpen) {
			this.useWindow();
		} else if (dt > 0) {
			this.useBar(); // not behind a pause menu
		}
		if (this._dirty) {
			this._dirty = false;
			this.show();
		}
		if (this._unsaved) this.save();
	}

	private closed(): void {
		this._wasOpen = false;
		this._chosen = this._pulled = this._target = null;
		this._parts.Pulled.visible = false;
		this._dirty = true;
	}

	private useBar(): void {
		for (let slot = 1; slot <= this.quick; slot++) {
			if (input.keyPressed(digit(slot))) this.pick(slot);
		}
		if (this.quick === 0) return;
		const step = Number(input.padPressed("right bumper")) - Number(input.padPressed("left bumper"));
		if (step !== 0) {
			this._quickNow = ((this._quickNow - 1 + step + this.quick) % this.quick) + 1;
			this._dirty = true;
		}
		if (input.padPressed(this.padUse as PadButton)) this.use(this._quickNow);
	}

	// Chooses a slot of the quick bar, and uses what is in it.
	private pick(slot: number): void {
		this._quickNow = slot;
		this._dirty = true;
		this.use(slot);
	}

	// The slot under the mouse or a finger, or the one that keys or a gamepad chose. If a mouse lies still on
	// another one, the one that came last counts.
	private under(): number | null {
		const before = this._over;
		const now = new Set<number>();
		let under: number | null = null;
		const fingers = input.touch();
		this._cells.forEach((cell, index) => {
			const slot = index + 1;
			if (!cell.hovered && !(fingers && cell.held)) return;
			now.add(slot);
			if (under === null || !before.has(slot) || (slot === this._pointed && before.has(under))) under = slot;
		});
		this._over = now;
		return under;
	}

	private useWindow(): void {
		const under = this.under();
		this.pull(under);
		if (under !== this._pointed) {
			this._pointed = under;
			this._dirty = true;
		}
		if (under === null) return;
		if (asked(USE)) this.use(under);
		else if (asked(SPLIT) || input.mousePressed("right")) this.split(under);
		else if (asked(DROP)) this.drop(under);
		for (let slot = 1; slot <= this.quick; slot++) {
			if (input.keyPressed(digit(slot))) this.move(under, slot);
		}
	}

	// A stack goes along with the mouse or a finger that holds it, and into the slot where it is let go.
	private pull(under: number | null): void {
		const picture = this._parts.Pulled;
		if (this._pulled !== null && !this._cells[this._pulled - 1].held) {
			// A finger that is gone is on nothing any more, so what it was on last counts.
			const from = this._pulled;
			const to = input.touch() ? this._target : under;
			this._pulled = this._target = null;
			picture.visible = false;
			this._dirty = true;
			if (to !== null && to !== from) {
				this._chosen = null;
				this.move(from, to);
			}
		}
		const stack = under !== null && this.bag().at(under);
		if (this._pulled === null && stack && this._cells[under! - 1].held) {
			this._pulled = under;
			this._middle = onScreen().minus(way(this._cells[under! - 1]));
			this.draw(picture, this._known.get(stack.item));
		}
		if (this._pulled !== null) {
			const cell = this._cells[this._pulled - 1];
			const over = cell.heldOver;
			const target = over && over !== cell ? this._number.get(over) ?? null : null;
			if (target !== this._target) {
				this._target = target;
				this._dirty = true;
			}
			const at = this._middle.plus(way(cell));
			const position = input.touch() ? at.plus(LIFTED) : at;
			picture.set("UiElement", { position, visible: input.touch() ? over !== cell : under !== this._pulled });
		}
	}

	onClick(button: Entity): void {
		const { Use, Split, Drop } = this._parts;
		const slot = this._number.get(button);
		if (button.name === "Open") this.open();
		else if (this._chosen !== null && button === Use) this.use(this._chosen);
		else if (this._chosen !== null && button === Split) this.split(this._chosen);
		else if (this._chosen !== null && button === Drop) this.drop(this._chosen);
		else if (slot && this._small.includes(button)) this.pick(slot);
		else if (slot) this.choose(slot);
	}

	// The first slot is what to move, and the second one where to. With a mouse or a finger, another
	// item is chosen instead, because those can pull a stack onto it.
	private choose(slot: number): void {
		const from = this._chosen;
		const stack = this.bag().at(slot);
		this._chosen = null;
		if (from !== null && from !== slot
			&& (!stack || stack.item === this.bag().at(from)?.item || this._cells[slot - 1].focused)) {
			this.move(from, slot);
		} else if (stack && from !== slot) {
			this._chosen = slot;
		}
		this._dirty = true;
	}

	// --------------------------------------------------------- how it looks

	// After every change: shows it, tells the player, and saves it.
	private changed(): void {
		const bag = this.bag();
		this._dirty = this._unsaved = true;
		if (this._chosen !== null && !bag.at(this._chosen)) this._chosen = null;
		const player = find(this.who);
		if (!player) return;
		for (const item of this._known.keys()) {
			const count = bag.count(item);
			if (count !== (this._told.get(item) ?? 0)) {
				this._told.set(item, count);
				player.send("onInventory", item, count);
			}
		}
	}

	private draw(object: Entity, item?: Look): void {
		object.set("UiIcon", item ? { name: item.icon, color: item.color } : { name: "" });
	}

	private showCell(cell: Entity, stack: Stack | null, on: boolean): void {
		const looks = stack ? `${stack.item} ${stack.count}` : "";
		cell.on = on;
		if (this._shown.get(cell) === looks) return;
		this._shown.set(cell, looks);
		this.draw(part(cell, "Picture"), stack ? this._known.get(stack.item) : undefined);
		part(cell, "Count").text = stack && stack.count > 1 ? String(stack.count) : "";
	}

	private show(): void {
		const bag = this.bag();
		this._cells.forEach((cell, index) => this.showCell(cell, bag.at(index + 1), [this._chosen, this._target].includes(index + 1)));
		this._small.forEach((cell, index) => this.showCell(cell, bag.at(index + 1), index + 1 === this._quickNow));
		this._parts.Bar.visible = !this.isOpen();
		this.showDetails();

		const held = (this.quick > 0 && bag.at(this._quickNow)?.item) || "";
		const player = find(this.who);
		if (held !== this._held && player) {
			this._held = held;
			player.send("onHoldItem", held);
		}
	}

	// What was chosen, or else what the mouse is on.
	private showDetails(): void {
		const { "Item picture": picture, "Item name": title, About, Use, Split, Drop } = this._parts;
		const bag = this.bag();
		const chosen = this._chosen !== null ? bag.at(this._chosen) : null;
		const stack = chosen ?? (this._pointed !== null ? bag.at(this._pointed) : null);
		const item = stack ? this._known.get(stack.item) : undefined;
		this.draw(picture, item ?? NOTHING);
		title.text = stack?.item ?? "Nothing chosen";
		About.text = item?.about ?? "Choose a stack, or pull it to another slot.";
		Use.enabled = chosen !== null && item?.does !== "";
		Split.enabled = chosen !== null && chosen.count > 1;
		Drop.enabled = chosen !== null;
	}

	// Shows the keys or the buttons of what the player uses. Fingers have none.
	private lookAtDevice(): void {
		const device = input.touch() ? "fingers" : actions.scheme() === "Gamepad" ? "pad" : "keys";
		if (this._device === device) return;
		this._device = device;
		for (const key of this._keys) key.visible = device === "keys";
		const [use, split, drop] = [USE, SPLIT, DROP].map((what) => what.key.toUpperCase());
		const help = device === "pad"
			? [["Y", "Use"], ["X", "Split"], ["RT", "Drop"], ["B", "Close"]]
			: [[use, "Use"], [split, "Split"], [drop, "Drop"], [`1 - ${this.quick}`, "Quick bar"]];
		help.forEach(([key, what], index) => {
			const one = part(this._parts.Help, `Help ${index + 1}`);
			one.visible = device !== "fingers" && (index < 3 || device === "pad" || this.quick > 0);
			part(one, "Key").text = key;
			part(one, "What").text = what;
		});
		part(this._parts.Help, "Finger help").visible = device === "fingers";
	}

	// A short line above the quick bar.
	private say(text: string): void {
		const note = this._parts.Note;
		note.text = text;
		note.visible = true;
		this.cancel(this._fading);
		this._fading = this.after(NOTE_SECONDS, () => {
			note.visible = false;
		});
	}

	private sound(name: string): void {
		audio.play(`${HOME}${name}.wav`, { volume: this.volume, variation: 0.05 });
	}

	// Wide screens have what was chosen beside the slots, and high ones below them.
	private fit(): void {
		const size = ui.size();
		const fingers = input.touch();
		if (this._size.equals(size) && this._fingers === fingers) return;
		this._size = size;
		this._fingers = fingers;
		this._dirty = true;
		const grid = high(Math.min(MOST_ROWS, Math.ceil((this.slots - this.quick) / COLUMNS)));
		const quick = high(Math.ceil(this.quick / COLUMNS));
		const left = vec(COLUMNS * SLOT + (COLUMNS - 1) * GAP + 2 * EDGE, grid + (quick > 0 ? quick + LINE + 2 * GAP : 0) + GAP + HELP);
		const isWide = size.x >= left.x + SPACE + DETAILS.x + 2 * PADDING.x + 2 * EDGE;
		const content = isWide
			? vec(left.x + SPACE + DETAILS.x, Math.max(left.y, DETAILS.y))
			: vec(left.x, left.y + SPACE + LOW);
		const tall = Math.min(content.y + HEAD + 2 * PADDING.y, size.y - 2 * EDGE);

		const { Window, Content, Left, Slots, "Quick slots": quickSlots, Details, Actions, Use, Split, Drop, Bar, Note } = this._parts;
		Window.set("UiElement", { size: vec(content.x + 2 * PADDING.x, tall) });
		Content.set("UiList", { direction: isWide ? "Right" : "Down" });
		Left.set("UiElement", { size: left });
		Slots.set("UiElement", { size: vec(left.x, grid) });
		quickSlots.set("UiElement", { size: vec(left.x, quick) });
		Details.set("UiElement", { size: isWide ? DETAILS : vec(left.x, LOW) });
		Actions.set("UiElement", { size: vec(0, isWide ? 3 * BUTTON + 2 * BETWEEN : BUTTON) });
		Actions.set("UiList", { direction: isWide ? "Down" : "Right", align: isWide ? "Stretch" : "Center" });
		const wide = isWide ? 0 : (left.x - 2 * INSIDE - 2 * BETWEEN) / 3;
		for (const button of [Use, Split, Drop]) button.set("UiElement", { size: vec(wide, BUTTON) });
		const up = fingers && size.y > size.x ? ABOVE_FINGERS : 16;
		Bar.set("UiElement", { position: vec(0, -up) });
		Note.set("UiElement", { position: vec(0, -up - SMALL - 20) });
	}
}
