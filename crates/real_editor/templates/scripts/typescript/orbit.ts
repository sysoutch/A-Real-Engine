import { Controls } from "./controls.ts";

const RADIANS = Math.PI / 180; // in one degree

// Stays behind the player and turns around them with the mouse, a finger or
// the right stick. Click to catch the mouse, press Escape to let it go.
export default class Orbit extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	distance = 7; // meters
	height = 1; // looks at a place this far above the middle of the player
	turn = 0; // degrees around the player at the start
	tilt = 20; // degrees above the player at the start
	mouseSpeed = 0.15; // degrees per pixel
	stickSpeed = 150; // degrees per second
	private _free = false;

	update(dt: number): void {
		const player = find(this.target);
		if (!this.active || !player) return;
		if (input.keyPressed("escape")) this._free = true;
		else if (input.mousePressed("left") && !ui.hovered()) this._free = false;
		input.lockMouse(!this._free);

		const moved = Controls.look().times(this.mouseSpeed);
		const stick = vec(input.padAxis("right x"), -input.padAxis("right y")).times(this.stickSpeed * dt);
		this.turn -= moved.x + stick.x;
		this.tilt = Math.max(-10, Math.min(80, this.tilt + moved.y + stick.y));

		const turn = this.turn * RADIANS;
		const tilt = this.tilt * RADIANS;
		const flat = Math.cos(tilt);
		const away = vec(Math.sin(turn) * flat, Math.sin(tilt), Math.cos(turn) * flat);
		const middle = player.position.plus(vec(0, this.height, 0));
		// Never behind a wall: comes closer if something is in the way.
		const hit = physics.raycast(middle, away, this.distance, player);
		const distance = hit ? Math.max(hit.distance - 0.3, 0.5) : this.distance;
		this.entity.position = middle.plus(away.times(distance));
		this.entity.lookAt(middle);
	}
}
