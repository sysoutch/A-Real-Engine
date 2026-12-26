import { Controls } from "./controls.ts";

const SMALLEST = 0.001; // a scale of zero would break what belongs to the body

// Looks through the eyes of the player. The mouse, a finger or the right stick
// turns the view. Click to catch the mouse, press Escape to let it go.
export default class FirstPerson extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	eyeHeight = 0.7; // above the middle of the player
	turn = 0; // degrees to the left at the start
	mouseSpeed = 0.15; // degrees per pixel
	stickSpeed = 150; // degrees per second
	private _tilt = 0;
	private _free = false;

	update(dt: number): void {
		const player = find(this.target);
		if (!player) return;
		// Nobody sees their own body from the inside.
		const size = this.active ? SMALLEST : 1;
		player.children[0].scale = vec(size, size, size);
		if (!this.active) return;

		if (input.keyPressed("escape")) this._free = true;
		else if (input.mousePressed("left") && !ui.hovered()) this._free = false;
		input.lockMouse(!this._free);

		const moved = Controls.look().times(this.mouseSpeed);
		const stick = vec(input.padAxis("right x"), -input.padAxis("right y")).times(this.stickSpeed * dt);
		this.turn -= moved.x + stick.x;
		this._tilt = Math.max(-85, Math.min(85, this._tilt - moved.y - stick.y));

		this.entity.position = player.position.plus(vec(0, this.eyeHeight, 0));
		this.entity.rotation = vec(this._tilt, this.turn, 0);
	}
}
