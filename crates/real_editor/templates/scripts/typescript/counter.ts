// A text that counts what is left of something, such as coins or targets.
// When nothing is left, R or a tap on the text starts the scene again.
export default class Counter extends Script {
	count = "Coin"; // the name of the objects
	label = "Coins left";
	done = "All collected! Press R or tap here to play again";
	private _left = 0;

	update(): void {
		this._left = findAll(this.count).length;
		if (this._left > 0) {
			this.entity.text = `${this.label}: ${this._left}`;
			return;
		}
		this.entity.text = this.done;
		if (input.keyPressed("r") || input.padPressed("start")) scene.restart();
	}

	onClick(): void {
		if (this._left === 0) scene.restart();
	}
}
