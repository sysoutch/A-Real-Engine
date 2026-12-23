import { game } from "./game.js";

const random = (from, to) => from + Math.floor(Math.random() * (to - from + 1));

export default class Camera extends Script {
	offset = vec(0, 8, 9);
	softness = 0.15; // seconds to catch up

	update(dt) {
		const player = find("Player");
		if (!player) return;
		const { entity } = this;
		if (!game.started) {
			// Behind the first menu, it flies around the island.
			const angle = Math.sin(time.now() * 0.12) * 0.9;
			entity.position = vec(Math.sin(angle) * 17, 8.5, Math.cos(angle) * 17);
			entity.lookAt(vec(0, -1, 0));
			return;
		}
		const part = 1 - Math.exp(-dt / this.softness);
		entity.position = entity.position.lerp(player.position.plus(this.offset), part);
		entity.lookAt(player.position);
	}

	// All coins are collected: a party, then the menu.
	celebrate() {
		this.task(function* () {
			const middle = find("Player").position;
			for (let burst = 0; burst < 6; burst++) {
				const away = vec(random(-5, 5), random(-1, 1), random(-6, 1));
				particles.play("confetti", middle.plus(away));
				audio.play("coin", { pitch: 0.8, variation: 0.3 });
				yield 0.35;
			}
			find("Interface").script("interface").win();
		});
	}
}
