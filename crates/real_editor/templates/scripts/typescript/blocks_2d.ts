import { Controls } from "./controls.ts";

// Builds with blocks on a grid. The left mouse button or a finger puts a block
// at that place, the right mouse button takes a block away.
export default class Blocks extends Script {
	block = "prefabs/block.prefab.ron";

	update(): void {
		const { put, take } = Controls.build();
		const mouse = camera.mouse();
		if ((!put && !take) || !mouse) return;
		const place = vec(Math.floor(mouse.x + 0.5), Math.floor(mouse.y + 0.5), 0);
		const there = physics.at(place);
		if (take) {
			for (const object of there) {
				if (object.name === "Block") {
					audio.play("hit", { variation: 0.2 });
					object.destroy();
				}
			}
		} else if (there.length === 0) {
			spawn(this.block, place);
			audio.play("click");
		}
	}
}
