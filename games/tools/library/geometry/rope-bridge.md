# Rope bridge

## Variables
- length: number = 7, shown: "How far it is from one end to the other, in meters"
- width: number = 1.3, shown: "How wide the boards are, in meters"
- sag: number = 0.55, shown: "How much lower the middle hangs, in meters"
- missing: number = 0.06, shown: "The share of boards that fell out: 0 for none"
- color: text = "#8f6236", shown: "The color of the boards"

## Steps
- half = length / 2
- way = curve(point_1: [0, 0, 0 - half], point_2: [0, 0 - sag * 0.75, 0 - half / 2], point_3: [0, 0 - sag, 0], point_4: [0, 0 - sag * 0.75, half / 2], point_5: [0, 0, half], soft: true, steps: 6)
- there = thin out(points: points along(curve: way, apart: 0.25, upright: false), keep: 1 - missing, seed: 6)
- loose = vary points(points: there, move: [0.03, 0.006, 0.01], turn: [3, 3, 2], seed: 2)
- toned = store on points(points: loose, name: "tone", value: random each(high: 0.6, seed: 9))
- board = bevel(shape: box(size: [width, 0.05, 0.2]), width: 0.01)
- boards = paint(shape: place copies(points: toned, shape_1: board), color: mix colors(a: color, b: "#4a3320", part: stored number(name: "tone")))
- side = width / 2 - 0.08
- low rope = tube(curve: move curve(curve: way, move: [side, -0.05, 0]), radius: 0.03, end_radius: 0.03, sides: 8)
- high rope = tube(curve: move curve(curve: way, move: [side, 0.9, 0]), radius: 0.03, end_radius: 0.03, sides: 8)
- hangers = place copies(points: points along(curve: move curve(curve: way, move: [side, 0.42, 0]), apart: 0.75), shape_1: cylinder(radius: 0.014, top: 0.014, height: 0.95, sides: 6))
- ropes = paint(shape: join shapes(shape_1: low rope, shape_2: high rope, shape_3: hangers), color: "#c7a873")
- post = paint(shape: bevel(shape: cylinder(radius: 0.1, top: 0.085, height: 1.6, sides: 10), width: 0.02), color: "#5b3b20")
- posts = join shapes(shape_1: transform(shape: post, move: [side, 0.3, half]), shape_2: transform(shape: post, move: [side, 0.3, 0 - half]))
- one side = join shapes(shape_1: ropes, shape_2: posts)
- result(shape: join shapes(shape_1: boards, shape_2: mirror(shape: one side, axis: "x")))
