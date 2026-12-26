import { Controls } from "./controls.ts";

type Wishes = ReturnType<typeof Controls.fly>;

// Flies an airplane. The component "PlanePhysics" does the hard part: wings that
// only carry when air flows over them, and that stall when it is too slow.
// This only tells it what the player wants. An "Airplane" on it or inside it
// moves its propeller and rudders by itself.
export default class Plane extends Script {
	twoD = false; // seen from the side in a 2D game
	invert = false; // up and down the other way around, like the stick of a real one
	faster = 0.7; // how much of the throttle a second changes
	bump = 9; // a crash, if it gets this much slower at once, in meters per second
	far = 600; // meters from the start; from there on the plane turns back by itself
	sea = -0.3; // lower than this it is in the water
	hum = 0.6; // how loud the engine is

	// These are for the other scripts too.
	home!: Vector;
	heading!: Vector;
	throttle!: number;
	lost!: boolean;
	crashed: Vector | null = null; // the place where it did

	private _engine = 0;
	private _waits = 0;
	private before!: Vector;

	start(): void {
		this.home = this.entity.position;
		this.heading = this.entity.rotation;
		this.throttle = 0;
		this.lost = false;
		this.before = vec();
	}

	fixedUpdate(dt: number): void {
		const { entity } = this;
		if (this.crashed) {
			// It stays where it is, or sinks.
			if (this.crashed.y < 0) this.crashed.y -= dt;
			entity.teleport(this.crashed);
			entity.fly(0, 0, 0);
			return;
		}
		const now = entity.velocity;
		if (now.distance(this.before) > this.bump) {
			this.crash("explosion", "explosion");
			return;
		}
		if (entity.position.y < this.sea) {
			this.crash("splash", "hit");
			return;
		}
		this.before = now;

		const wants = Controls.fly();
		if (this.invert) wants.pitch = -wants.pitch;
		this.throttle = Math.max(0, Math.min(1, this.throttle + wants.throttle * this.faster * dt));
		this.turnBack(wants);
		// The flaps come out by themselves, to land and take off slowly.
		const slow = entity.airSpeed < entity.get("PlanePhysics").stall_speed * 1.5;
		const flaps = slow && (this.throttle < 0.6 || entity.grounded);
		const brake = wants.brake || (this.throttle === 0 && wants.throttle < 0);
		entity.fly(this.throttle, wants.pitch, wants.roll, wants.yaw, flaps ? 1 : 0, brake);
	}

	// Out over the open sea there is nothing, so the plane leans towards home.
	private turnBack(wants: Wishes): void {
		const { entity } = this;
		const away = entity.position.minus(this.home);
		away.y = 0;
		this.lost = away.length() > this.far;
		if (!this.lost || away.dot(entity.velocity) < 0) return;
		if (this.twoD) wants.pitch = 1; // half a loop
		else wants.roll = entity.right.dot(away) > 0 ? -0.8 : 0.8;
	}

	update(dt: number): void {
		const { entity } = this;
		if (Controls.restart()) {
			this.back();
		} else if (this.crashed) {
			this._waits -= dt;
			if (this._waits < 0) this.back();
		}
		// The engine needs a moment to follow, and so does its sound.
		const wanted = this.crashed ? 0 : this.throttle;
		this._engine += (wanted - this._engine) * (1 - Math.exp(-dt * 2.5));
		const speed = entity.airSpeed;
		entity.tune({
			volume: this.crashed ? 0 : this.hum * (0.25 + 0.6 * this._engine),
			pitch: 0.55 + 0.45 * this._engine + speed * 0.004,
		});
		const shown = find("Flight");
		if (shown) {
			const height = Math.max(0, entity.position.y - this.home.y);
			shown.text = `${Math.round(speed * 3.6)} km/h\n${Math.round(height)} m high`;
			find("Throttle")!.value = this.throttle;
		}
	}

	private crash(effect: string, sound: string): void {
		const place = this.entity.position;
		const above = place.plus(vec(0, 1, 0));
		this.crashed = place;
		this._waits = 1.6;
		this.throttle = 0;
		particles.play(effect, above, { scale: 3 });
		particles.play("smoke", above, { scale: 3 });
		audio.play(sound);
	}

	// To where it started.
	private back(): void {
		const { entity } = this;
		this.crashed = null;
		this.throttle = 0;
		this.before = vec();
		entity.rotation = this.heading;
		entity.teleport(this.home);
		entity.fly(0, 0, 0);
	}
}
