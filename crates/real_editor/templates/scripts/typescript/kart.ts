// Drives a car. The component "CarPhysics" does the hard part: springs, grip and
// slides. This only tells it what the player wants. A "Car" inside it shows
// its wheels where they really are.
const DEEP = 0.4; // meters of water above the middle of the car
const SLOW = 1; // meters per second: a car that stands in the water does not get out
const ENDS = 2; // meters from its middle to its nose and its tail
const DRY = 1; // meters above the water that count as land
const APART = 0.5; // seconds between two places on land that it keeps
const KEPT = 3; // it goes back to the oldest of so many, well before the shore

type Spot = { place: Vector; heading: Vector };

export default class Kart extends Script {
	active = true; // garage.ts turns this off while the player chooses
	twoD = false; // seen from above in a 2D game
	lowest = -10; // further down, the car has fallen off the world
	sinks = 0.8; // seconds in the water until it is back on land
	private home!: Spot;
	private land: Spot[] = [];
	private since = 0;
	private wet = 0;

	start(): void {
		this.home = { place: this.entity.position, heading: this.entity.rotation };
	}

	fixedUpdate(dt: number): void {
		const { entity } = this;
		if (this.active) {
			const throttle = actions.value("Vehicle/Throttle");
			const steer = actions.value("Vehicle/Steer");
			const handbrake = actions.held("Vehicle/Handbrake");
			entity.drive(throttle, steer, handbrake);
		} else {
			entity.drive(0, 0, true); // it waits
		}
		if (!this.twoD) this.keepOnLand(dt);
	}

	keepOnLand(dt: number): void {
		const { entity } = this;
		const place = entity.position;
		const waterAt = water.height(place);
		const deep = waterAt !== null && place.y < waterAt - DEEP;
		// On the shore, its tail can be under water while its middle is not.
		const lowest = place.y - Math.abs(entity.forward.y) * ENDS;
		const stands = waterAt !== null && lowest < waterAt && Math.abs(entity.carSpeed) < SLOW;
		if (deep || stands) {
			if (deep && this.wet === 0) particles.play("splash", vec(place.x, waterAt, place.z), { scale: 2 });
			this.wet += dt;
		} else {
			this.wet = 0;
		}
		if (place.y < this.lowest || this.wet > this.sinks) {
			this.back(this.land[0] ?? this.home);
			return;
		}
		this.since += dt;
		const dry = waterAt === null || place.y > waterAt + DRY;
		if (this.since > APART && dry && entity.grounded && entity.up.y > 0.8) {
			this.since = 0;
			this.land.push({ place, heading: entity.rotation });
			if (this.land.length > KEPT) this.land.shift();
		}
	}

	update(): void {
		if (this.active && actions.pressed("Restart")) this.back(this.home);
		const shown = find("Speed");
		if (shown) shown.text = `${Math.round(Math.abs(this.entity.carSpeed) * 3.6)} km/h`;
	}

	// To where it started, or was last on land.
	back(to: Spot): void {
		this.entity.rotation = to.heading;
		this.entity.teleport(to.place);
		this.land = [];
		this.since = this.wet = 0;
	}
}
