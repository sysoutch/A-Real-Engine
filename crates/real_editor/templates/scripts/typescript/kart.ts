import { Controls } from "./controls.ts";

// Drives a car. The component "CarPhysics" does the hard part: springs, grip and
// slides. This only tells it what the player wants. A "Car" inside it shows
// its wheels where they really are.
export default class Kart extends Script {
	active = true; // garage.ts turns this off while the player chooses
	twoD = false; // seen from above in a 2D game
	lowest = -10; // further down, the car has fallen off the world
	private home!: Vector;
	private heading!: Vector;

	start(): void {
		this.home = this.entity.position;
		this.heading = this.entity.rotation;
	}

	fixedUpdate(): void {
		const { entity } = this;
		if (this.active) {
			const { throttle, steer, handbrake } = Controls.drive();
			entity.drive(throttle, steer, handbrake);
		} else {
			entity.drive(0, 0, true); // it waits
		}
		if (!this.twoD && entity.position.y < this.lowest) this.back();
	}

	update(): void {
		if (this.active && Controls.restart()) this.back();
		const shown = find("Speed");
		if (shown) shown.text = `${Math.round(Math.abs(this.entity.carSpeed) * 3.6)} km/h`;
	}

	// To where it started.
	back(): void {
		this.entity.rotation = this.heading;
		this.entity.teleport(this.home);
	}
}
