import { game } from "./game.js";

const HELP = "Collect all coins, and do not let the spiky ball catch you.";

function clock(seconds) {
	const rest = String(Math.floor(seconds % 60)).padStart(2, "0");
	return `${Math.floor(seconds / 60)}:${rest}`;
}

// Belongs to the object that everything on the screen is inside of, so it hears
// about all buttons.
export default class Interface extends Script {
	start() {
		this.coins = 0;
		this.seconds = 0;
		this.won = false;
		find("Volume").value = game.volume;
		// A page in a browser cannot end itself.
		find("Quit").visible = platform() !== "web";
		// On a phone there are buttons on the screen instead of keys.
		find("Keys").visible = !input.touch();
		if (game.started) {
			this.close();
		} else {
			this.open("Coin rush", HELP, "Play");
		}
	}

	// Marks the style in use. A web page around the game can change it too.
	showStyle() {
		if (this.style === style.get()) return;
		this.style = style.get();
		find("Stylized").set("UiPanel", { border: this.style === "stylized" ? 2 : 0 });
		find("Low poly").set("UiPanel", { border: this.style === "low poly" ? 2 : 0 });
	}

	open(title, help, button) {
		game.playing = false;
		find("Title").text = title;
		find("Help").text = help;
		find("Play").text = button;
		find("Menu").visible = true;
		find("Status").visible = game.started;
		find("Pause").visible = false;
		// Before and after a round, the world goes on behind the menu.
		const paused = game.started && !this.won;
		time.setSpeed(paused ? 0 : 1);
	}

	close() {
		game.playing = true;
		find("Menu").visible = false;
		find("Status").visible = true;
		find("Pause").visible = true;
		time.setSpeed(1);
	}

	// Called by the camera after the party.
	win() {
		this.won = true;
		const { best } = game;
		let help = `All coins in ${clock(this.seconds)}.`;
		if (best === null) {
			help += " Can you do it faster?";
		} else if (this.seconds < best) {
			help += " That is your fastest round!";
		} else {
			help += ` Your fastest round took ${clock(best)}.`;
		}
		game.best = Math.min(best ?? this.seconds, this.seconds);
		this.open("You win!", help, "Play again");
	}

	update(dt) {
		this.showStyle();
		if (game.playing) this.seconds += dt;
		this.coins = Math.max(this.coins, game.coinsLeft);
		find("Coins").text = `${this.coins - game.coinsLeft} / ${this.coins}`;
		find("Time").text = clock(this.seconds);
		if (input.keyPressed("escape") || input.padPressed("start")) {
			if (game.playing) {
				this.open("Paused", HELP, "Go on");
			} else if (game.started && find("Menu").visible && !this.won) {
				this.close();
			}
		}
	}

	onClick(button) {
		audio.play("click");
		switch (button.name) {
			case "Pause":
				// Not during the party after the last coin.
				if (game.playing) this.open("Paused", HELP, "Go on");
				break;
			case "Stylized":
			case "Low poly":
				style.set(button.name.toLowerCase());
				break;
			case "Quit":
				quit();
				break;
			default:
				if (this.won) {
					scene.restart();
				} else {
					game.started = true;
					this.close();
				}
		}
	}

	onChange(bar, value) {
		const icon = value === 0 ? "speaker-x" : value < 0.5 ? "speaker-low" : "speaker-high";
		find("Volume icon").icon = icon;
		game.volume = value;
		audio.setVolume("effects", value);
		audio.setVolume("interface", value);
	}
}
