import { Controls } from "./controls.ts";

// Buttons on the screen for phones and tablets. Belongs to the object that the
// buttons are inside of, and tells controls.ts which of them are held.
export default class Touch extends Script {
	onlyOnPhones = true; // hide the buttons until a finger is used

	update(): void {
		const { entity } = this;
		const fingers = input.touch();
		entity.visible = fingers || !this.onlyOnPhones;
		// The list of keys helps nobody who has none.
		const help = find("Help");
		if (help) help.visible = !fingers;
		for (const button of entity.children) {
			// Nothing at all for a button that is hidden.
			const held = entity.visible && button.visible ? button.held : undefined;
			Controls.tapped[button.name] = held && !Controls.held[button.name];
			Controls.held[button.name] = held;
		}
	}
}
