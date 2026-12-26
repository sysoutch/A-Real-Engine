import { Controls } from "./controls.ts";

// Forward and right as the camera sees them, flat on the ground.
function cameraAxes(): [Vector, Vector] {
	const view = find("Camera");
	if (!view) return [vec(0, 0, -1), vec(1, 0, 0)];
	// A camera that looks straight down has no forward: use the top of the picture.
	const forward = Math.abs(view.forward.y) > 0.95 ? view.up : view.forward;
	const { right } = view;
	forward.y = 0;
	right.y = 0;
	return [forward.normalized(), right.normalized()];
}

// Walks and jumps in a 3D world. Needs a CharacterController. With Swimming and
// Climbing on the same object, the velocity moves it in water and up walls too.
export default class Walk extends Script {
	speed = 6; // meters per second
	jump = 8;
	sideOnly = false; // for games seen from the side: only left and right
	private home!: Vector;
	private body!: Entity;
	private _jumpAsked = false;

	start(): void {
		this.home = this.entity.position;
		this.body = this.entity.children[0];
	}

	// A key press lasts one frame, so it is remembered for the next physics step.
	update(): void {
		if (Controls.jump()) this._jumpAsked = true;
	}

	// Movement belongs here, because it runs in step with the physics.
	fixedUpdate(): void {
		const { entity } = this;
		const want = Controls.move();
		let way = vec(want.x, 0, 0);
		if (!this.sideOnly) {
			const [forward, right] = cameraAxes();
			way = right.times(want.x).plus(forward.times(want.y));
		}

		let up = entity.velocity.y;
		// A jump also lets go of a wall and leaps out of the water.
		if (this._jumpAsked && (entity.grounded || entity.climbing || entity.swimming)) {
			up = this.jump;
			audio.play("jump", { variation: 0.1 });
		}
		this._jumpAsked = false;
		if (entity.swimming && Controls.dive()) up = -this.speed * 0.5;
		entity.velocity = vec(way.x * this.speed, up, way.z * this.speed);

		if (way.length() > 0.1) this.body.lookAt(entity.position.plus(way));
		// Fell off the world: back to the start.
		if (entity.position.y < -10) entity.teleport(this.home);
	}
}
