// Stays behind a plane and looks where it flies. It leans a little with the plane.
export default class FlyCamera extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	distance = 14; // meters behind
	height = 4;
	softness = 0.2; // seconds to catch up
	lean = 0.3; // how much it leans with the plane, from 0 to 1
	private way: Vector | null = null;
	private _bank = 0;

	update(dt: number): void {
		const { entity } = this;
		const plane = find(this.target);
		if (!this.active || !plane) {
			this.way = null;
			return;
		}
		// Where it flies and where it points are not the same.
		let way = plane.forward;
		if (plane.airSpeed > 8) {
			way = way.lerp(plane.velocity.normalized(), 0.6).normalized();
		}
		const part = 1 - Math.exp(-dt / this.softness);
		if (this.way) way = this.way.lerp(way, part);
		// Straight up there is no left and right, so it never looks quite so high.
		way.y = Math.max(-0.9, Math.min(0.9, way.y));
		way = way.normalized();
		this.way = way;
		this._bank += (plane.bank * this.lean - this._bank) * part;

		const middle = plane.position.plus(vec(0, 1.5, 0));
		let away = vec(0, this.height, 0).minus(way.times(this.distance));
		// Never inside a hill or under water.
		const hit = physics.raycast(middle, away, away.length(), plane);
		if (hit) away = away.normalized().times(Math.max(hit.distance - 0.5, 3));
		const place = middle.plus(away);
		place.y = Math.max(place.y, 1);
		entity.position = place;
		entity.lookAt(middle.plus(way.times(this.distance)));
		entity.turn(vec(0, 0, -this._bank));
	}
}
