import { Controls } from "./controls.ts";

// Changes between two camera scripts of this object with a key or a button.
export default class SwitchView extends Script {
	key: Key = "v";
	first = "first_person"; // the names of the two script files
	second = "follow";

	update(): void {
		if (!Controls.changeView(this.key)) return;
		const first = this.entity.script(this.first);
		const second = this.entity.script(this.second);
		[first.active, second.active] = [second.active, first.active];
		// A view that turns with the mouse catches it again by itself.
		input.lockMouse(false);
	}
}
