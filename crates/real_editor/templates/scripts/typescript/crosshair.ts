import { Aim } from "./aim.ts";

// For what is only of use while the player turns the camera, such as the mark
// in the middle of the screen: shown then, and hidden otherwise.
export default class Crosshair extends Script {
	update(): void {
		this.entity.visible = Aim.looks();
	}
}
