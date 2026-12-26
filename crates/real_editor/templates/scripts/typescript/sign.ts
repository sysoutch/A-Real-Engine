// Shows its text while the player stands close. Needs a Collider that is a
// sensor, as large as "close" should be.
export default class Sign extends Script {
	text = "Hello!";

	onTouch(other: Entity): void {
		if (other.name !== "Player") return;
		const message = find("Message")!;
		message.text = this.text;
		message.visible = true;
	}

	onLeave(other: Entity): void {
		if (other.name === "Player") find("Message")!.visible = false;
	}
}
