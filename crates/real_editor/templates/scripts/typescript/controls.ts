// What the player wants, from the keyboard, a gamepad, or the buttons on a
// touch screen. touch.ts fills in `held` and `tapped` with the names of those
// buttons.
type Buttons = Record<string, boolean | undefined>;

const held: Buttons = {};
const tapped: Buttons = {};

// From -1 to 1: what a stick says, and the keys or buttons for more and less.
function axis(stick: number, more?: boolean, less?: boolean): number {
	return Math.max(-1, Math.min(1, stick + (more ? 1 : 0) - (less ? 1 : 0)));
}

export const Controls = {
	held,
	tapped,

	// X is right, Y is up or forward. The length is at most 1.
	move(): Vector {
		const way = input.direction();
		const x = way.x + (held.Right ? 1 : 0) - (held.Left ? 1 : 0);
		const y = way.y + (held.Up ? 1 : 0) - (held.Down ? 1 : 0);
		return vec(x, y, 0).limited(1);
	},

	// True in the frame in which the player asks for a jump.
	jump(): boolean {
		return input.keyPressed("space") || input.padPressed("a") || tapped.Jump === true;
	},

	// True while the player wants to go down in the water.
	dive(): boolean {
		return input.key("c") || input.pad("left bumper") || held.Dive === true;
	},

	// For cars: throttle and steering from -1 to 1, and whether the handbrake is on.
	// Unlike when walking, both can be all the way at once.
	drive() {
		const key = (name: Key, other: Key) => input.key(name) || input.key(other);
		const gas = axis(0, input.pad("right trigger"), input.pad("left trigger"));
		const wheel = input.padAxis("left x");
		const throttle = axis(axis(gas, key("w", "up"), key("s", "down")), held.Up, held.Down);
		return {
			throttle: throttle === 0 ? input.padAxis("left y") : throttle,
			steer: axis(axis(wheel, key("d", "right"), key("a", "left")), held.Right, held.Left),
			handbrake: input.key("space") || input.pad("a") || held.Handbrake === true,
		};
	},

	// For planes: pitch, 1 is nose up, roll and yaw, 1 is right, all from -1 to 1. The
	// throttle says whether the player wants more, 1, or less, -1.
	fly() {
		const { key, pad, padAxis } = input;
		return {
			pitch: axis(padAxis("left y"), key("up") || held.Up, key("down") || held.Down),
			roll: axis(
				padAxis("left x"),
				key("d") || key("right") || held.Right,
				key("a") || key("left") || held.Left,
			),
			yaw: axis(0, key("e") || pad("right bumper"), key("q") || pad("left bumper")),
			throttle: axis(
				0,
				key("w") || pad("right trigger") || held.Faster,
				key("s") || pad("left trigger") || held.Slower,
			),
			brake: key("space") || pad("a"),
		};
	},

	// True in the frame in which the player wants another plane.
	changePlane(key: Key): boolean {
		return input.keyPressed(key) || input.padPressed("x") || tapped.Plane === true;
	},

	// True in the frame in which the player wants on an animal, or off again.
	ride(): boolean {
		return input.keyPressed("e") || input.padPressed("x") || tapped.Ride === true;
	},

	// True in the frame in which the player wants to begin anew.
	restart(): boolean {
		return input.keyPressed("r") || input.padPressed("b");
	},

	// How far the player turns the view, in pixels: with the mouse, or with a
	// finger that is dragged over the game.
	look(): Vector {
		return input.mouseMoved().plus(input.dragged().times(1.5));
	},

	// True in the frame in which the player wants to see the game another way.
	changeView(key: Key): boolean {
		return input.keyPressed(key) || input.padPressed("y") || tapped.View === true;
	},

	// True in the frame in which the player puts a block, and in which they take
	// one away. With fingers there are buttons for both while a finger turns the
	// view. Otherwise a tap puts a block, or takes it while "Take" is held.
	build() {
		if (held.Build !== undefined) {
			return { put: tapped.Build === true, take: tapped.Take === true };
		}
		const tap = input.mousePressed("left") && !ui.hovered();
		const take = held.Take === true;
		return { put: tap && !take, take: input.mousePressed("right") || (tap && take) };
	},

	// True while the player shoots. A finger on the game counts, one on a button
	// does not. While a finger turns the view, there is a button for it.
	fire(): boolean {
		if (held.Shoot !== undefined) return held.Shoot;
		return (input.mouse("left") && !ui.hovered()) || input.pad("right trigger");
	},
};
