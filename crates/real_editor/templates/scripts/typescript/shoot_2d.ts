import { Controls } from "./controls.ts";

// Shoots at the mouse, or at the place a finger touches.
export default class Shoot extends Script {
	bullet = "prefabs/bullet.prefab.ron";
	speed = 18; // meters per second
	pause = 0.2; // seconds between two shots
	private _nextShot = 0;

	update(): void {
		const mouse = camera.mouse();
		if (!mouse || !Controls.fire() || time.now() < this._nextShot) return;
		this._nextShot = time.now() + this.pause;

		const from = this.entity.position;
		let way = mouse.minus(from);
		way.z = 0;
		way = way.normalized();
		// Starts beside the player, so that it does not hit them.
		const bullet = spawn(this.bullet, from.plus(way));
		bullet.velocity = way.times(this.speed);
		audio.play("hit", { volume: 0.5, variation: 0.2 });
	}
}
