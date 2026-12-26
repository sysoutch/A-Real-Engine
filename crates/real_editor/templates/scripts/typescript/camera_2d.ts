// Keeps the player in the picture of a 2D game.
export default class Camera2D extends Script {
	active = true; // other scripts can turn this off
	target = "Player";
	softness = 0.15; // seconds to catch up
	ahead = 0; // seconds to look ahead, to where the player goes
	lowest = -10000; // how low the camera goes

	update(dt: number): void {
		const { entity } = this;
		const player = find(this.target);
		if (!this.active || !player) return;
		const goal = player.position.plus(player.velocity.times(this.ahead));
		goal.y = Math.max(goal.y, this.lowest);
		goal.z = entity.position.z;
		entity.position = entity.position.lerp(goal, 1 - Math.exp(-dt / this.softness));
	}
}
