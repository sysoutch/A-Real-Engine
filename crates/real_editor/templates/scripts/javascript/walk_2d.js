import { Controls } from "./controls.js";

// Walks in a 2D world seen from above. Needs a RigidBody without gravity.
export default class Walk extends Script {
	speed = 6; // meters per second

	fixedUpdate() {
		this.entity.velocity = Controls.move().times(this.speed);
	}
}
