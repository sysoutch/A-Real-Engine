import { game } from "./game.js";

export default class Player extends Script {
	speed = 6; // meters per second
	jump = 8;
	deepest = -0.4; // in water, below this it cannot stand any more

	start() {
		this.home = this.entity.position;
		this.hero = this.entity.children[0];
		this.facing = vec(0, 0, 1);
		this.falling = 0;
	}

	// The hero turns to where the player runs. Which animation it shows is
	// decided by its AnimationStates.
	update(dt) {
		const move = this.entity.velocity;
		const way = vec(move.x, 0, move.z);
		if (way.length() > 0.3) {
			this.facing = this.facing.lerp(way.normalized(), Math.min(dt * 12, 1));
		}
		if (this.facing.length() > 0.05) {
			const feet = this.entity.position.minus(vec(0, 1, 0));
			// Models look towards us, but lookAt turns the back side to us.
			this.hero.lookAt(feet.minus(this.facing));
		}
	}

	// Movement belongs here, because it runs in step with the physics.
	fixedUpdate() {
		const { entity } = this;
		let want = vec();
		let up = entity.velocity.y;
		if (game.playing) {
			want = input.direction().times(this.speed);
			if (entity.grounded && (input.keyPressed("space") || input.padPressed("a"))) {
				up = this.jump;
				audio.play("jump", { variation: 0.1 });
			}
		}
		entity.velocity = vec(want.x, up, -want.y);

		// A puff where it lands.
		const feet = entity.position.minus(vec(0, 0.95, 0));
		if (entity.grounded && this.falling < -4 && feet.y > -0.3) {
			particles.play("dust", feet, { scale: 0.6 });
		}
		this.falling = entity.velocity.y;

		if (entity.position.y < this.deepest) this.hurt("splash");
	}

	// Called by the chaser too. Back to the start, but the coins stay collected.
	hurt(effect) {
		particles.play(effect, this.entity.position, { scale: effect === "explosion" ? 0.6 : 1 });
		audio.play("explosion");
		this.entity.teleport(this.home);
	}
}
