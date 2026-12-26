import { Controls } from "./controls.ts";

type Look = {
	name: string;
	style: "stylized" | "low poly" | "pixel art";
	flat?: boolean; // a camera without far and near, and pictures as bright as they are
	pictures?: boolean; // instead of models
	groups?: string[]; // what is there of the world
};
type View = {
	name: string;
	script: string; // of the camera
	offset?: Vector; // from the player to the camera
	flatOffset?: Vector; // the same in a flat world
};

const LOOKS: Look[] = [
	{ name: "3D", style: "stylized", groups: ["World 3D", "Models"] },
	{ name: "Low poly", style: "low poly", groups: ["World 3D", "Models"] },
	{ name: "2D", style: "stylized", flat: true, pictures: true },
	{ name: "Pixel art", style: "pixel art", flat: true, pictures: true },
	{ name: "2D in 3D", style: "stylized", pictures: true, groups: ["World 3D", "Cutouts"] },
	{ name: "Pixel art in 3D", style: "pixel art", pictures: true, groups: ["World 3D", "Cutouts"] },
];

const VIEWS: View[] = [
	{ name: "First person", script: "first_person" },
	{ name: "Third person", script: "orbit" },
	{ name: "Side", script: "follow", offset: vec(0, 2.5, 13), flatOffset: vec(0, 0, 20) },
	{ name: "From above", script: "follow", offset: vec(0, 16, 8), flatOffset: vec(0, 17.32, 10) },
	{ name: "Isometric", script: "follow", offset: vec(-11, 13, 11) },
];

const FLAT_SIZE = 14; // how many meters of a flat world fit on the screen, from top to bottom
const FLAT_ABOVE = 2.5; // from the side, more of the sky than of the ground
const [ON, OFF] = [[1, 0.62, 0.12, 1], [1, 1, 1, 0.1]]; // colors of the buttons
const [INK, PALE] = [[0.05, 0.02, 0, 1], [1, 1, 1, 1]]; // and of their icons
const ALWAYS = "Crates"; // the group that is there in every look

function named<T extends { name: string }>(list: T[], name: string): T {
	return list.find((one) => one.name === name) ?? list[0];
}

// What says whether this world is made of letters: flat ones have a choice of their own.
function letters(look: Look): "ascii2d" | "ascii3d" {
	return look.flat ? "ascii2d" : "ascii3d";
}

// The one after `name` for which `fits` is true.
function after<T extends { name: string }>(list: T[], name: string, fits: (one: T) => boolean): string {
	const index = list.indexOf(named(list, name));
	for (let step = 1; step <= list.length; step++) {
		const one = list[(index + step) % list.length];
		if (fits(one)) return one.name;
	}
	return name;
}

// Changes how the whole world looks and where it is seen from, with keys, a gamepad or
// the buttons inside this object. The player always moves in the same 3D world: only
// what is seen differs. The groups inside "World" are switched on and off for it.
export default class Hybrid extends Script {
	look = "3D"; // the names of the buttons in "Looks" and "Cameras"
	view = "Third person";
	ascii3d = false; // whether worlds with depth are made of letters
	ascii2d = false; // and flat ones
	lookKey: Key = "l";
	viewKey: Key = "v";
	asciiKey: Key = "t";

	start(): void {
		this.show();
	}

	// A flat world is only seen from the side and from above.
	private shownView(look: Look): View {
		const view = named(VIEWS, this.view);
		return look.flat && !view.flatOffset ? named(VIEWS, "Side") : view;
	}

	update(): void {
		const look = named(LOOKS, this.look);
		if (input.keyPressed(this.lookKey) || input.padPressed("x")) {
			this.look = after(LOOKS, this.look, () => true);
			this.show();
		} else if (Controls.changeView(this.viewKey)) {
			const fits = (view: View) => !look.flat || view.flatOffset !== undefined;
			this.view = after(VIEWS, this.shownView(look).name, fits);
			this.show();
		} else if (input.keyPressed(this.asciiKey) || input.padPressed("b")) {
			this[letters(look)] = !this[letters(look)];
			this.show();
		}
	}

	// One of the buttons was pressed.
	onToggle(button: Entity, on: boolean): void {
		if (button.name === "ASCII") this[letters(named(LOOKS, this.look))] = on;
		else if (!on) return;
		else if (button.parent?.name === "Looks") this.look = button.name;
		else this.view = button.name;
		this.show();
	}

	private show(): void {
		const look = named(LOOKS, this.look);
		const view = this.shownView(look);
		style.set(look.style);
		style.setAscii(this[letters(look)]);
		this.showWorld(look, view);
		this.showPlayer(look, view);
		this.showCamera(look, view);
		this.turnPictures(view);
		this.showButtons(look, view);
	}

	private showWorld(look: Look, view: View): void {
		const flat = view.name === "Side" ? "Flat side" : "Flat above";
		const groups = look.groups ?? ["Flat ground", flat];
		for (const group of find("World")!.children) {
			group.active = group.name === ALWAYS || groups.includes(group.name);
		}
		for (const coin of findAll("Coin")) {
			const [model, picture] = coin.children;
			model.active = !look.pictures;
			picture.active = look.pictures === true;
		}
	}

	private showPlayer(look: Look, view: View): void {
		const player = find("Player")!;
		const side = view.name === "Side";
		const eyes = view.name === "First person";
		for (const part of player.children) {
			if (part.name === "Body") {
				part.active = !look.pictures;
			} else if (part.name === "Side picture") {
				part.active = look.pictures === true && side;
				part.set("Sprite", { unlit: look.flat === true });
			} else if (part.name === "Picture") {
				part.active = look.pictures === true && !side && !eyes;
				part.set("Sprite", { unlit: look.flat === true });
			} else if (part.name === "Shadow") {
				part.active = look.flat === true && !side;
			}
		}
		player.script("walk").sideOnly = side;
		// The ground of another look may end earlier, and from the side there is one line only.
		const place = player.position;
		const z = side ? 0 : Math.max(-5.5, Math.min(4.8, place.z));
		const x = Math.max(-13.4, Math.min(43.4, place.x));
		if (x !== place.x || z !== place.z) player.teleport(vec(x, place.y + 0.1, z));
	}

	// The pictures look where the body did, as seen from the camera.
	private turnPictures(view: View): void {
		let away = view.offset;
		if (!away) {
			const turn = (find("Camera")!.script(view.script).turn * Math.PI) / 180;
			away = vec(Math.sin(turn), 0, Math.cos(turn));
		}
		const ahead = vec(-away.x, 0, -away.z).normalized();
		const right = vec(-ahead.z, 0, ahead.x);
		const player = find("Player")!;
		const way = player.children[0].forward;
		for (const part of player.children) {
			if (part.name === "Picture" || part.name === "Side picture") {
				part.playToward("idle", way.dot(right), way.dot(ahead));
			}
		}
	}

	private showCamera(look: Look, view: View): void {
		const camera = find("Camera")!;
		for (const name of ["first_person", "orbit", "follow"]) {
			camera.script(name).active = name === view.script;
		}
		if (look.flat) {
			camera.set("Camera", { projection: { type: "Orthographic", height: FLAT_SIZE }, sky: false });
		} else {
			camera.set("Camera", { projection: "Perspective", sky: true });
		}
		const offset = look.flat ? view.flatOffset : view.offset;
		if (offset) {
			const height = look.flat && view.name === "Side" ? FLAT_ABOVE : 0;
			const follow = camera.script("follow");
			follow.offset = offset;
			follow.height = height;
			camera.position = find("Player")!.position.plus(offset).plus(vec(0, height, 0));
			// A view that turns with the mouse catches it again by itself.
			input.lockMouse(false);
		}
	}

	private showButton(button: Entity, on: boolean): void {
		button.on = on;
		button.set("UiPanel", { color: on ? ON : OFF });
		button.set("UiIcon", { color: on ? INK : PALE });
	}

	// It has an icon, its name, and for which worlds it is.
	private showAscii(button: Entity, on: boolean, world: string): void {
		button.on = on;
		button.set("UiPanel", { color: on ? ON : OFF });
		const [icon, name, where] = button.children;
		icon.set("UiIcon", { color: on ? INK : PALE });
		name.set("UiText", { color: on ? INK : PALE });
		where.set("UiText", { color: on ? INK : PALE, text: world });
	}

	private showButtons(look: Look, view: View): void {
		const ascii = this[letters(look)];
		for (const row of this.entity.children) {
			if (row.name === "Looks") {
				for (const button of row.children) this.showButton(button, button.name === look.name);
			} else if (row.name === "Cameras") {
				for (const button of row.children) {
					this.showButton(button, button.name === view.name);
					button.visible = !look.flat || named(VIEWS, button.name).flatOffset !== undefined;
				}
			} else if (row.name === "ASCII") {
				this.showAscii(row, ascii, look.flat ? "in 2D" : "in 3D");
			} else if (row.name === "Chosen") {
				row.text = `${look.name}${ascii ? ", ASCII" : ""}, ${view.name}`;
			}
		}
	}
}
