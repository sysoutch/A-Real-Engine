import { Aim } from "./aim.ts";
import { Controls } from "./controls.ts";

// Shoots where the player points. Hold the left mouse button or the right
// trigger.
export default class Shoot extends Script {
	bullet = "prefabs/bullet.prefab.ron";
	speed = 30; // meters per second
	pause = 0.2; // seconds between two shots
	range = 60; // meters
	private _nextShot = 0;

	update(): void {
		if (!Controls.fire() || time.now() < this._nextShot) return;
		this._nextShot = time.now() + this.pause;

		const from = this.entity.position.plus(vec(0, 0.4, 0));
		let way: Vector;
		if (Aim.looks()) {
			// At what is in the middle of the screen, which is not straight ahead
			// of the player when the camera stands behind them.
			const { origin, direction } = Aim.ray();
			const hit = physics.raycast(origin, direction, this.range, this.entity);
			const target = hit ? hit.point : origin.plus(direction.times(this.range));
			way = target.minus(from);
		} else {
			way = Aim.onGround(from.y).minus(from);
			way.y = 0;
		}
		way = way.normalized();
		// Starts in front of the player, so that it does not hit them.
		const bullet = spawn(this.bullet, from.plus(way));
		bullet.velocity = way.times(this.speed);
		audio.play("hit", { volume: 0.5, variation: 0.2 });
	}
}
