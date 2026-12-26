// Where the player points: at the middle of the screen while the mouse turns
// the camera, and at the mouse otherwise.

// Camera scripts that turn with the mouse.
const LOOKING = ["first_person", "orbit"];

export const Aim = {
	looks() {
		const view = find("Camera");
		return view !== null && LOOKING.some((name) => view.script(name)?.active === true);
	},

	ray() {
		const view = find("Camera");
		if (view && Aim.looks()) {
			return { origin: view.worldPosition, direction: view.forward };
		}
		return camera.ray();
	},

	// The place on the ground that the player points at. `height` is how high the
	// ground is.
	onGround(height) {
		const { origin, direction } = Aim.ray();
		if (Math.abs(direction.y) < 0.001) return origin.plus(direction.times(100));
		return origin.plus(direction.times((height - origin.y) / direction.y));
	},
};
