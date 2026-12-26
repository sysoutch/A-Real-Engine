import { Controls } from "./controls.ts";

// Walks in a 2D world seen from above. Needs a RigidBody without gravity.
export default class Walk extends Script {
	speed = 6; // meters per second

	fixedUpdate(): void {
		this.entity.velocity = Controls.move().times(this.speed);
	}
}
