// Flies until it touches something. Objects with the right name are removed.
export default class Bullet extends Script {
	hits = "Target";
	life = 2; // seconds

	start(): void {
		this.after(this.life, () => this.entity.destroy());
	}

	onTouch(other: Entity): void {
		if (other.name === "Player" || other.name === this.entity.name) return;
		if (other.name === this.hits) {
			particles.play("explosion", other.worldPosition, { scale: 0.5 });
			audio.play("explosion", { variation: 0.2 });
			other.destroy();
		}
		this.entity.destroy();
	}
}
