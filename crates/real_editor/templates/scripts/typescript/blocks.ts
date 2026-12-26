import { Aim } from "./aim.ts";
import { Controls } from "./controls.ts";

// The middle of the grid cell that a place is in.
function cell(place: Vector): Vector {
	return vec(Math.floor(place.x + 0.5), Math.floor(place.y) + 0.5, Math.floor(place.z + 0.5));
}

// Builds with blocks on a grid of one meter. The left mouse button puts a
// block where the player points, the right one takes a block away.
export default class Blocks extends Script {
	block = "prefabs/block.prefab.ron";
	reach = 8; // meters from the player, while the mouse turns the camera

	update(): void {
		const { put, take } = Controls.build();
		if (!put && !take) return;
		const ray = Aim.ray();
		const hit = physics.raycast(ray.origin, ray.direction, 200, this.entity);
		if (!hit) return;
		// The camera may stand behind the player, so it is not what counts.
		const feet = this.entity.position;
		if (Aim.looks() && hit.point.distance(feet) > this.reach) return;
		if (take) {
			if (hit.object.name === "Block") {
				audio.play("hit", { variation: 0.2 });
				hit.object.destroy();
			}
			return;
		}
		// Half a block away from the surface is inside the free cell next to it.
		const place = cell(hit.point.plus(hit.normal.times(0.5)));
		// Not where the player stands.
		const away = place.minus(feet);
		if (Math.abs(away.x) < 1 && Math.abs(away.z) < 1 && Math.abs(away.y) < 1.5) return;
		spawn(this.block, place);
		audio.play("click");
	}
}
