// Without up and down, so that bumps do not shake the picture.
function level(way: Vector): Vector {
	return vec(way.x, 0, way.z);
}

// Stays behind a kart and turns with it. In a drift it looks where the kart goes,
// so that one sees the kart from the side.
export default class Chase extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	distance = 8; // meters behind
	height = 3.5;
	softness = 0.12; // seconds to catch up
	drift = 0.5; // how much it looks where the kart goes, from 0 to 1
	private way: Vector | null = null;

	update(dt: number): void {
		const { entity } = this;
		const kart = find(this.target);
		if (!this.active || !kart) {
			this.way = null;
			return;
		}
		let way = level(kart.forward).normalized();
		const moves = level(kart.velocity);
		if (moves.length() > 4 && moves.dot(way) > 0) {
			way = way.lerp(moves.normalized(), this.drift).normalized();
		}
		const part = 1 - Math.exp(-dt / this.softness);
		// A kart that lies on its nose points nowhere.
		if (way.length() > 0.5) {
			this.way = this.way ? this.way.lerp(way, part).normalized() : way;
		}
		if (!this.way) return;
		const behind = kart.position.minus(this.way.times(this.distance)).plus(vec(0, this.height, 0));
		const height = entity.position.y;
		// Fast karts must not get away, but up and down stays soft.
		entity.position = vec(behind.x, height + (behind.y - height) * part, behind.z);
		entity.lookAt(vec(kart.position.x, entity.position.y - this.height + 1, kart.position.z));
	}
}
