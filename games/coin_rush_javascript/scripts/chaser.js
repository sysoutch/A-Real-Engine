import { game } from "./game.js";
import Player from "./player.js";

export default class Chaser extends Script {
	speed = 2.5; // meters per second
	rest = 2; // seconds before it starts, and after it caught the player
	#waited = 0;

	start() {
		this.home = this.entity.position;
		this.face = this.entity.children[1];
	}

	// The ball rolls, but its face always looks at the player.
	update() {
		const player = find("Player");
		if (player) {
			const { position } = this.entity;
			const goal = player.position;
			this.face.lookAt(vec(goal.x, position.y, goal.z));
		}
	}

	fixedUpdate(dt) {
		const player = find("Player");
		if (!player || !game.playing) return;
		this.#waited += dt;
		if (this.#waited < this.rest) return;
		const { entity } = this;
		const way = player.position.minus(entity.position);
		way.y = 0;
		const velocity = way.normalized().times(this.speed);
		velocity.y = entity.velocity.y;
		entity.velocity = velocity;

		if (entity.position.y < -4) entity.teleport(this.home);
	}

	onTouch(other) {
		const player = other.script(Player);
		if (player && game.playing && this.#waited >= this.rest) {
			player.hurt("explosion");
			this.#waited = 0;
		}
	}
}
