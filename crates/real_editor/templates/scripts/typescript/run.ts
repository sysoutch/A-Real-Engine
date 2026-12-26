import { Controls } from "./controls.ts";

// Runs and jumps in a 2D world seen from the side. Needs a CharacterController.
export default class Run extends Script {
	speed = 7; // meters per second
	jump = 11;
	private home!: Vector;
	private _jumpAsked = false;

	start(): void {
		this.home = this.entity.position;
	}

	// A key press lasts one frame, so it is remembered for the next physics step.
	update(): void {
		if (Controls.jump()) this._jumpAsked = true;
	}

	// Movement belongs here, because it runs in step with the physics.
	fixedUpdate(): void {
		const { entity } = this;
		let up = entity.velocity.y;
		if (this._jumpAsked && entity.grounded) {
			up = this.jump;
			audio.play("jump", { variation: 0.1 });
		}
		this._jumpAsked = false;
		entity.velocity = vec(Controls.move().x * this.speed, up, 0);

		// Fell off the world: back to the start.
		if (entity.position.y < -12) entity.teleport(this.home);
	}
}
