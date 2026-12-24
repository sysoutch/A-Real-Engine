// The one script in TypeScript, to show that both can be mixed.
import { game } from "./game.js";
import Player from "./player.js";

export default class Coin extends Script {
	turnSpeed: number = 120; // degrees per second
	private taken = false;

	start(): void {
		game.coinsLeft += 1;
	}

	update(dt: number): void {
		this.entity.turn(vec(0, this.turnSpeed * dt, 0));
	}

	onTouch(other: Entity): void {
		// The chaser rolls through coins without taking them.
		if (this.taken || !other.script(Player)) return;
		this.taken = true;
		game.coinsLeft -= 1;
		audio.play("coin", { variation: 0.05 });
		other.playOver("Cheer");
		particles.play("glitter", this.entity.position);
		this.entity.destroy();
		if (game.coinsLeft === 0) {
			game.playing = false;
			find("Camera")!.script("camera").celebrate();
		}
	}
}
