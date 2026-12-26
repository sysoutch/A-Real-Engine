// Looks ahead from a car: over the steering wheel of a kart, or over the hood.
// garage.ts knows where that is.
export default class Seat extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	height = 0.77; // above the middle of the car
	ahead = -0.25; // ahead of its middle, or behind it
	down = 0.25; // how far down it looks, in meters per meter ahead

	update(): void {
		const kart = find(this.target);
		if (!this.active || !kart) return;
		const { forward, up } = kart;
		const place = kart.position.plus(forward.times(this.ahead)).plus(up.times(this.height));
		this.entity.position = place;
		this.entity.lookAt(place.plus(forward).minus(up.times(this.down)));
	}
}
