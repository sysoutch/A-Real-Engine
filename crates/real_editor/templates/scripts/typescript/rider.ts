import { Controls } from "./controls.ts";

// Gets on the animal that stands close, and off again. What another script sets as
// the velocity then moves the animal. Animals need a Mount.
export default class Rider extends Script {
	animal = "Horse";
	reach = 3; // meters

	private nearest(): Entity | null {
		let nearest: Entity | null = null;
		let closest = this.reach;
		for (const animal of findAll(this.animal)) {
			const far = animal.position.minus(this.entity.position).length();
			if (far < closest) {
				nearest = animal;
				closest = far;
			}
		}
		return nearest;
	}

	update(): void {
		if (!Controls.ride()) return;
		if (this.entity.riding) {
			this.entity.getOff();
			return;
		}
		const animal = this.nearest();
		if (animal) this.entity.ride(animal);
	}
}
