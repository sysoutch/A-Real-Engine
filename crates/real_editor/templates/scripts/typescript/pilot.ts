const KEYS = {
	start: "Hold W for full throttle",
	up: "Now hold the up arrow to take off",
	stall: "Too slow! Let the nose sink, and more throttle",
	far: "Nothing but water out there. Turning back",
	land: "All rings! Now land on the runway",
	landed: "What a landing! Press R to fly again",
};
type Hint = keyof typeof KEYS;
// The same for those who play with fingers.
const FINGERS: Partial<Record<Hint, string>> = {
	start: "Hold the plus for full throttle",
	up: "Now hold the arrow up to take off",
	landed: "What a landing!",
};

// Tells the player what to do next: how to take off, when the wings stall, and
// to land in the end. Belongs to the text that shows it.
export default class Pilot extends Script {
	target = "Player";
	rings = "Ring"; // what there is to collect
	private _flew = false;

	private says(plane: Entity): Hint | null {
		const flies = plane.script("plane");
		if (flies.crashed) {
			this._flew = false;
			return null;
		}
		if (flies.lost) return "far";
		const stall = plane.get("PlanePhysics").stall_speed;
		const all = findAll(this.rings).length === 0;
		if (plane.grounded) {
			if (this._flew && all) return "landed";
			if (plane.airSpeed > stall * 1.05 && flies.throttle > 0.5) return "up";
			return flies.throttle < 0.9 && !this._flew ? "start" : null;
		}
		// Off the ground for good, and not only over a bump.
		this._flew ||= plane.position.y > 6;
		if (plane.stalled > 0.5) return "stall";
		return all ? "land" : null;
	}

	update(): void {
		const plane = find(this.target);
		const says = plane && this.says(plane);
		this.entity.visible = says !== null;
		if (says) this.entity.text = (input.touch() && FINGERS[says]) || KEYS[says];
	}
}
