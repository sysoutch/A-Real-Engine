// Follows the player from a fixed angle: from the side, from above, or from a
// corner. The offset decides which.
export default class Follow extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	offset = vec(0, 18, 3); // from the player to the camera
	softness = 0.15; // seconds to catch up
	height = 0; // looks at a place this far above the middle of the player

	update(dt: number): void {
		const { entity } = this;
		const player = find(this.target);
		if (!this.active || !player) return;
		const part = 1 - Math.exp(-dt / this.softness);
		const place = player.position.plus(this.offset).plus(vec(0, this.height, 0));
		entity.position = entity.position.lerp(place, part);
		// Always the same angle, also while it catches up.
		entity.lookAt(entity.position.minus(this.offset));
	}
}
