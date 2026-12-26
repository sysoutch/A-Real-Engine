type Physics = Record<string, number | string>;
type Kind = {
	kind?: string; // if the engine calls it something else than the button
	size: Vector;
	eyes: Vector;
	open?: boolean;
	stripes?: string;
	spoiler?: boolean;
	rack?: boolean;
	physics: Physics;
};
type Color = [number, number, number];

// Sizes in meters. `physics` changes the component "CarPhysics" of the player, whose
// fields are explained in the editor. `eyes` is where the camera is in first
// person, above the ground and ahead of the middle: over the steering wheel of a
// kart, and over the hood of the others.
const KINDS: Record<string, Kind> = {
	Kart: {
		size: vec(1.35, 1.05, 2), eyes: vec(0, 1.07, -0.25), open: true, stripes: "One", spoiler: true,
		physics: { top_speed: 19, acceleration: 11, grip: 2, stiffness: 2.6, travel: 0.09, lean: 0.12 },
	},
	Small: {
		size: vec(1.65, 1.48, 3.4), eyes: vec(0, 1.25, 0.95), rack: true,
		physics: { top_speed: 18, acceleration: 9, grip: 1.7, lean: 0.35, driven: "Front" },
	},
	Sports: {
		size: vec(1.92, 1.2, 4.3), eyes: vec(0, 1.12, 0.6), stripes: "Two", spoiler: true,
		physics: { top_speed: 25, acceleration: 13, grip: 1.95, stiffness: 2.2, travel: 0.1, lean: 0.2 },
	},
	"Off-road": {
		kind: "OffRoad", size: vec(1.85, 1.9, 3.9), eyes: vec(0, 1.55, 0.95), rack: true,
		physics: { top_speed: 17, acceleration: 12, grip: 1.6, travel: 0.24, stiffness: 1.2, lean: 0.4, driven: "All" },
	},
	Pickup: {
		size: vec(1.95, 1.8, 5), eyes: vec(0, 1.45, 1.5),
		physics: { top_speed: 20, acceleration: 8, grip: 1.45, travel: 0.18, stiffness: 1.3, drift: 0.3 },
	},
	Van: {
		size: vec(1.9, 2.15, 4.6), eyes: vec(0, 1.6, 2),
		physics: { top_speed: 16, acceleration: 6, grip: 1.45, travel: 0.16, stiffness: 1.2, lean: 0.5, driven: "Front" },
	},
};

// What a kind does not say.
const USUAL: Physics = { stiffness: 1.5, travel: 0.14, lean: 0.35, drift: 0.4, steering: 34, driven: "Back" };
// A 2D track is smaller, so everything on it is slower.
const SLOWER_2D: Record<string, number> = { top_speed: 0.56, acceleration: 0.56, grip: 0.8, steering: 0.6 };

// As a color picker shows them: red, green and blue.
const COLORS: Color[] = [
	[208, 42, 30], [240, 122, 24], [244, 194, 28], [74, 148, 66],
	[25, 163, 163], [36, 83, 180], [232, 112, 156], [36, 40, 46],
];
const LIGHT: Color = [240, 236, 226];
const DARK: Color = [36, 40, 46];
const PALE = 3; // the color that needs dark stripes

// The bars go from the slowest to the fastest car.
const BARS: [string, string, number, number][] = [
	["Speed bar", "top_speed", 12, 25],
	["Acceleration bar", "acceleration", 3, 13],
	["Grip bar", "grip", 1.1, 2],
];

// Components store light, which is not what a color picker shows.
function light(color: Color): Vector {
	const [red, green, blue] = color.map((part) => (part / 255) ** 2.2);
	return vec(red, green, blue);
}

// How the kind that is chosen differs from the other buttons.
const CHOSEN = { raised: light([46, 78, 140]), line: light([120, 170, 255]), border: 3 };
const VIEWS = ["chase", "seat", "follow", "camera_2d"];

// Lets the player choose a car before driving, and again whenever they like.
// Belongs to the object "Garage" of the interface. Its buttons are named like the
// kinds of cars above, "Color 1" and so on. The engine builds each car from the
// numbers of its component "Car", so there is no model to load.
export default class Garage extends Script {
	key: Key = "c"; // opens the choice again
	size = 1; // of the cars in the world
	twoD = false; // seen from above in a 2D game
	kind = "Kart"; // what is chosen first
	color = 1;

	private player!: Entity;
	private car!: Entity;
	private driver!: Entity;
	private camera!: Entity;
	private lens: any;
	private view: any = null; // the camera script that rests meanwhile
	private _angle = 215;
	private _choosing = false;
	private _fresh = 0; // frames until the panel is there and Enter means Drive
	private _screen = 0;
	private _covered = 0;

	start(): void {
		this.player = find("Player")!;
		this.car = find("Car")!;
		this.driver = find("Driver")!;
		this.camera = find("Camera")!;
		this.lens = this.camera.get("Camera").projection;
		find(this.kind)!.on = true;
		find(`Color ${this.color}`)!.on = true;
		this.build();
		this.open(true);
		this.showDriver();
	}

	// Between choosing and driving.
	private open(on: boolean): void {
		this._choosing = on;
		find("Choice")!.visible = on;
		find("Change car")!.visible = !on;
		find("Interface")!.visible = !on;
		this.player.script("kart").active = !on;
		if (on) {
			for (const name of VIEWS) {
				const script = this.camera.script(name);
				if (script?.active) {
					this.view = script;
					script.active = false;
				}
			}
			this._fresh = 3;
		} else {
			if (this.view) this.view.active = true;
			ui.focus();
		}
		if (this.twoD) {
			// Closer while choosing.
			this.lens.height *= on ? 0.5 : 2;
			this.camera.set("Camera", { projection: this.lens });
		}
	}

	// Makes the car that is chosen.
	private build(): void {
		const kind = KINDS[this.kind];
		this.car.set("Car", {
			kind: kind.kind ?? this.kind,
			width: kind.size.x,
			height: kind.size.y,
			length: kind.size.z,
			color: light(COLORS[this.color - 1]),
			accent: light(this.color === PALE ? DARK : LIGHT),
			stripes: kind.stripes ?? "None",
			spoiler: kind.spoiler ?? false,
			rack: kind.rack ?? false,
		});

		// What it bumps into things with is as long and wide as the car.
		const box = this.player.get("Collider").shape;
		const long = kind.size.z * this.size;
		box.size = this.twoD ? vec(kind.size.x * this.size, long, 1) : vec(kind.size.x, box.size.y, long);
		this.player.set("Collider", { shape: box });

		const physics: Physics = { ...USUAL };
		for (const [name, value] of Object.entries(kind.physics)) {
			const slower = this.twoD ? (SLOWER_2D[name] ?? 1) : 1;
			physics[name] = typeof value === "number" ? value * slower : value;
		}
		this.player.set("CarPhysics", physics);
		const seat = this.camera.script("seat");
		if (seat) {
			seat.height = kind.eyes.y + this.car.position.y;
			seat.ahead = kind.eyes.z;
		}

		for (const [bar, name, low, high] of BARS) {
			find(bar)!.value = (Number(kind.physics[name]) - low) / (high - low);
		}
		for (const name of Object.keys(KINDS)) {
			const button = find(name)!;
			button.remove("UiTheme");
			if (name === this.kind) button.set("UiTheme", CHOSEN);
		}
		COLORS.forEach((_, index) => {
			find(`Color ${index + 1}`)!.icon = index + 1 === this.color ? "check" : "";
		});
	}

	// One row of buttons on a wide screen, two on a narrow one.
	private arrange(): void {
		const screen = ui.size();
		if (this._screen === screen.x) return;
		this._screen = screen.x;
		const wide = screen.x >= 1240;
		const width = wide ? 1152 : 656;
		const columns = wide ? 6 : 3;
		const resize = (name: string, x: number, y: number) => {
			find(name)!.set("UiElement", { size: vec(x, y) });
		};
		resize("Kinds", width, 0);
		resize("Rest", width, 0);
		for (const name of Object.keys(KINDS)) resize(name, (width - 10 * (columns - 1)) / columns, 76);
		COLORS.forEach((_, index) => resize(`Color ${index + 1}`, wide ? 56 : 73, 56));
		resize("Drive", wide ? 176 : 212, 62);
		this._covered = (wide ? 212 : 378) / screen.y;
	}

	update(dt: number): void {
		this.arrange();
		if (!this._choosing) {
			if (input.keyPressed(this.key) || input.padPressed("x")) this.open(true);
			this.showDriver();
			return;
		}
		this._fresh -= 1;
		if (this._fresh === 0) ui.focus(find("Drive"));
		// The panel covers the lower part of the picture, so the car is above the middle.
		const covered = this._covered;
		const place = this.player.position;
		const { size } = KINDS[this.kind];
		if (this.twoD) {
			const y = place.y - this.lens.height * covered * 0.5;
			this.camera.position = vec(place.x, y, this.camera.position.z);
			return;
		}
		// Goes around the car, or where a finger or the mouse drags it.
		let dragged = input.dragged().x;
		if (input.mouse("left") && !ui.hovered()) dragged += input.mouseMoved().x;
		this._angle += dt * 14 - dragged * 0.4;
		const turn = (this._angle * Math.PI) / 180;
		let away = (2.4 + size.z * 0.55) / (1 - covered);
		if (ui.size().x < ui.size().y) away *= 1.55;
		const side = vec(Math.sin(turn) * away, 1.1 + size.y * 0.5, Math.cos(turn) * away);
		this.camera.position = place.plus(side);
		this.camera.lookAt(place.minus(vec(0, away * covered * 0.5, 0)));
	}

	// Karts are open. Through the driver's eyes, the driver would be in the way.
	private showDriver(): void {
		const inside = this.camera.script("seat")?.active === true;
		this.driver.active = KINDS[this.kind].open === true && (this._choosing || !inside);
	}

	onToggle(button: Entity, on: boolean): void {
		if (!on) return;
		if (button.name in KINDS) this.kind = button.name;
		else this.color = Number(button.name.replace("Color ", ""));
		this.build();
		this.showDriver();
	}

	onClick(button: Entity): void {
		if (button.name === "Drive") this.open(false);
		else if (button.name === "Change car") this.open(true);
	}
}
