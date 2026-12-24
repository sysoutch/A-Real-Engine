// Keyboard and mouse, or two thumbs: the left one walks, the right one looks
// around, and a tap on the right jumps.
export function makeControls(canvas) {
	const keys = new Set();
	addEventListener("keydown", (event) => { keys.add(event.code); });
	addEventListener("keyup", (event) => { keys.delete(event.code); });
	const held = (...codes) => (codes.some((code) => keys.has(code)) ? 1 : 0);

	const thumbs = new Map();
	let hasTapped = false;
	const controls = {
		around: 0,
		above: 1.15,
		stick() {
			const way = {
				x: held("KeyD", "ArrowRight") - held("KeyA", "ArrowLeft"),
				y: held("KeyS", "ArrowDown") - held("KeyW", "ArrowUp"),
			};
			for (const thumb of thumbs.values()) {
				if (!thumb.walks) continue;
				way.x += (thumb.x - thumb.from.x) / 60;
				way.y += (thumb.y - thumb.from.y) / 60;
			}
			const length = Math.max(1, Math.hypot(way.x, way.y));
			return { x: way.x / length, y: way.y / length };
		},
		jumps() {
			const jumps = hasTapped || keys.has("Space");
			hasTapped = false;
			return jumps;
		},
	};
	canvas.addEventListener("pointerdown", ({ pointerId, pointerType, clientX: x, clientY: y, timeStamp }) => {
		const walks = pointerType === "touch" && x < window.innerWidth / 2;
		thumbs.set(pointerId, { x, y, walks, from: { x, y }, at: timeStamp });
	});
	window.addEventListener("pointermove", ({ pointerId, clientX: x, clientY: y }) => {
		const thumb = thumbs.get(pointerId);
		if (!thumb) return;
		if (!thumb.walks) {
			controls.around -= (x - thumb.x) * 0.006;
			controls.above = Math.min(1.5, Math.max(0.4, controls.above - (y - thumb.y) * 0.004));
		}
		Object.assign(thumb, { x, y });
	});
	window.addEventListener("pointerup", ({ pointerId, pointerType, timeStamp }) => {
		const thumb = thumbs.get(pointerId);
		thumbs.delete(pointerId);
		if (!thumb || thumb.walks || pointerType !== "touch") return;
		if (timeStamp - thumb.at < 250 && Math.hypot(thumb.x - thumb.from.x, thumb.y - thumb.from.y) < 12) hasTapped = true;
	});
	return controls;
}
