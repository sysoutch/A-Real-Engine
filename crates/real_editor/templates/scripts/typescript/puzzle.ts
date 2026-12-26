// A text that says how many crates stand on a mark, and when all do.
export default class Puzzle extends Script {
	twoD = false; // squares lie on X and Y instead of X and Z
	done = "Solved! Press R or tap here to play again";

	private isOnAMark(crate: Entity, marks: Entity[]): boolean {
		return marks.some((mark) => {
			const apart = crate.position.minus(mark.position);
			// Marks lie below the crates.
			if (this.twoD) apart.z = 0;
			else apart.y = 0;
			return apart.length() < 0.2;
		});
	}

	update(): void {
		const crates = findAll("Crate");
		const marks = findAll("Mark");
		const placed = crates.filter((crate) => this.isOnAMark(crate, marks)).length;
		const solved = placed === crates.length;
		this.entity.text = solved ? this.done : `In place: ${placed} of ${crates.length}`;
		if (input.keyPressed("r") || input.padPressed("start")) scene.restart();
	}

	onClick(): void {
		scene.restart();
	}
}
