// Sleeps at its place until the player comes close, and then follows around
// every wall. Who gets caught is back at the start. Needs a NavAgent.
export default class Slime extends Script {
	sight = 7; // meters
	reach = 1.3; // how close is caught
	hops = 9; // how quickly it hops

	private home!: Vector;
	private body!: Entity;
	private size!: Vector;
	private floor!: Vector;
	private player!: Entity;
	private beginning!: Vector;
	private _awake = false;
	private _time = 0;
	private _said = 0;

	start(): void {
		this.home = this.entity.position;
		this.body = this.entity.children[0];
		this.size = this.body.scale;
		this.floor = this.body.position;
		this.player = find("Player")!;
		this.beginning = this.player.position;
	}

	update(dt: number): void {
		const far = this.player.position.distance(this.entity.position);
		if (this._awake) {
			if (far < this.reach) this.catch();
			else if (far > this.sight * 2) this.goHome();
		} else if (far < this.sight) {
			this._awake = true;
			this.entity.walkTo(this.player);
			audio.play("jump", { pitch: 0.6 });
		}
		this.hop(dt);
		if (this._said > 0) {
			this._said -= dt;
			// Signs use the same box, and hide it when one leaves them.
			const message = find("Message")!;
			message.text = "The slime got you! It loses you if you run.";
			message.visible = this._said > 0;
		}
	}

	private catch(): void {
		audio.play("jump", { pitch: 0.4 });
		this.player.teleport(this.beginning);
		this._said = 3;
		this.goHome();
	}

	private goHome(): void {
		this._awake = false;
		this.entity.walkTo(this.home);
	}

	// Its body is stretched and squashed while it walks, and breathes at rest.
	private hop(dt: number): void {
		const { body, size, floor } = this;
		const moves = this.entity.walking;
		this._time += dt * (moves ? this.hops : 2);
		const wave = Math.sin(this._time);
		const much = moves ? 0.16 : 0.05;
		const tall = 1 + wave * much;
		const wide = 1 - wave * much * 0.5;
		body.scale = vec(size.x * wide, size.y * tall, size.z * wide);
		// Its underside stays on the ground, or jumps a bit.
		const up = moves ? Math.max(wave, 0) * 0.25 : 0;
		body.position = vec(floor.x, floor.y + (tall - 1) * 0.4 + up, floor.z);
	}
}
