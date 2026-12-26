// Something the player collects by touching it.
export default class Pickup extends Script {
	turnSpeed = 120; // degrees per second
	sound = "coin";
	_taken = false;

	update(dt) {
		this.entity.turn(vec(0, this.turnSpeed * dt, 0));
	}

	onTouch(other) {
		if (this._taken || other.name !== "Player") return;
		this._taken = true;
		audio.play(this.sound, { variation: 0.05 });
		particles.play("glitter", this.entity.worldPosition);
		this.entity.destroy();
	}
}
