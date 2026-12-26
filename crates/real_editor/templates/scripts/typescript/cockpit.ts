// Looks out of a plane, and leans and climbs with it. hangar.ts knows where
// that is for each plane.
export default class Cockpit extends Script {
	active = true; // switch_view.ts turns this on and off
	target = "Player";
	eyes = vec(0, 1.98, -1.2); // from the middle of the plane, on the ground
	down = 4; // degrees that the pilot looks down

	update(): void {
		const { entity, eyes } = this;
		const plane = find(this.target);
		if (!this.active || !plane) return;
		entity.position = plane.position
			.plus(plane.right.times(eyes.x))
			.plus(plane.up.times(eyes.y))
			.minus(plane.forward.times(eyes.z));
		entity.rotation = plane.rotation;
		entity.turn(vec(-this.down, 0, 0));
	}
}
