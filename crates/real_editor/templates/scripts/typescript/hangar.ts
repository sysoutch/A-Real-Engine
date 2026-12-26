import { Controls } from "./controls.ts";

type Color = [number, number, number];
type Kind = {
	kind: string;
	length: number;
	span: number;
	eyes: Vector;
	sound: string;
	distance: number;
	physics: Record<string, number>;
	// As a color picker shows them.
	color: Color;
	accent: Color;
	stripes: string;
};

// Sizes in meters. `physics` changes the component "PlanePhysics", whose fields are
// explained in the editor. `eyes` is where the camera is in first person:
// over the nose.
const KINDS: Kind[] = [
	{
		kind: "Trainer", length: 7, span: 9.6, eyes: vec(0, 1.98, -1.2), sound: "propeller", distance: 14,
		physics: { top_speed: 42, stall_speed: 13, acceleration: 9, roll: 2.4, pitch: 1.5 },
		color: [233, 231, 226], accent: [205, 56, 48], stripes: "One",
	},
	{
		kind: "Stunt", length: 6.4, span: 7.4, eyes: vec(0, 1.95, -0.5), sound: "propeller", distance: 13,
		physics: { top_speed: 58, stall_speed: 15, acceleration: 13, roll: 3.8, pitch: 2 },
		color: [249, 196, 48], accent: [48, 63, 101], stripes: "Two",
	},
	{
		kind: "Biplane", length: 6.2, span: 7.8, eyes: vec(0, 2.36, 0.25), sound: "propeller", distance: 13,
		physics: { top_speed: 35, stall_speed: 11, acceleration: 8, roll: 2.8, pitch: 1.9 },
		color: [210, 63, 48], accent: [238, 226, 198], stripes: "One",
	},
	{
		kind: "Jet", length: 10.5, span: 7.6, eyes: vec(0, 2.2, -4.1), sound: "jet engine", distance: 19,
		physics: { top_speed: 90, stall_speed: 21, acceleration: 17, roll: 3.4, pitch: 1.3 },
		color: [161, 173, 184], accent: [70, 121, 178], stripes: "One",
	},
];

// Components keep colors as light.
function light(color: Color): Vector {
	const [red, green, blue] = color.map((part) => (part / 255) ** 2.2);
	return vec(red, green, blue);
}

// Changes the plane while it stands on the ground. The engine builds each one from the
// numbers of its component "Airplane", so there is no model to load.
export default class Hangar extends Script {
	key: Key = "c";
	twoD = false; // the plane is inside the player in a 2D game
	private _chosen = 0;

	update(): void {
		const plane = this.entity;
		if (!Controls.changePlane(this.key) || !plane.grounded || plane.airSpeed > 1) return;
		this._chosen = (this._chosen + 1) % KINDS.length;
		this.choose(KINDS[this._chosen]);
		audio.play("click");
	}

	private choose(kind: Kind): void {
		const plane = this.entity;
		const shown = this.twoD ? find("Airplane")! : plane;
		shown.set("Airplane", {
			kind: kind.kind,
			length: kind.length,
			span: kind.span,
			color: light(kind.color),
			accent: light(kind.accent),
			stripes: kind.stripes,
		});
		plane.set("PlanePhysics", kind.physics);
		plane.set("AudioSource", { sound: kind.sound });
		// It drops the last bit onto its wheels.
		const flies = plane.script("plane");
		plane.teleport(flies.home.plus(vec(0, 0.2, 0)));
		plane.rotation = flies.heading;
		const camera = find("Camera")!;
		const cockpit = camera.script("cockpit");
		if (cockpit) cockpit.eyes = kind.eyes;
		const behind = camera.script("fly_camera");
		if (behind) behind.distance = kind.distance;
	}
}
