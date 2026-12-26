import { Controls } from "./controls.ts";

// The object that fills a square, if any.
function at(place: Vector, ignore: Entity): Entity | undefined {
	return physics.at(place).find((object) => object !== ignore);
}

// Moves from square to square, and pushes crates. Walls and crates need a
// Collider, so that the player can ask what is on a square.
export default class Step extends Script {
	seconds = 0.12; // for one step
	twoD = false; // squares lie on X and Y instead of X and Z
	private _moving = false;

	private slide(object: Entity, to: Vector): void {
		const from = object.position;
		this._moving = true;
		const go = (part: number) => {
			object.position = from.lerp(to, part);
		};
		const done = () => {
			this._moving = false;
		};
		this.tween(this.seconds, go, { ease: "linear", done });
	}

	update(): void {
		if (this._moving) return;
		const want = Controls.move();
		let x = 0;
		let y = 0;
		if (Math.abs(want.x) > 0.5) x = Math.sign(want.x);
		else if (Math.abs(want.y) > 0.5) y = Math.sign(want.y);
		else return;

		const step = this.twoD ? vec(x, y, 0) : vec(x, 0, -y);
		const to = this.entity.position.plus(step);
		const there = at(to, this.entity);
		if (there) {
			// A crate moves if the square behind it is free.
			if (there.name !== "Crate" || at(to.plus(step), there)) return;
			this.slide(there, there.position.plus(step));
			audio.play("click");
		}
		this.slide(this.entity, to);
	}
}
