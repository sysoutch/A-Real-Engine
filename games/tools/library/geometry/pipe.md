# Pipe

## Variables
- path: curve = [[-2, 0.5, 0], [0, 0.5, 0], [0.6, 0.5, 0.6], [0.6, 0.5, 2]], shown: "Where the pipe goes. Drag its points in the scene"
- radius: number = 0.18, shown: "How thick the pipe is: from its middle to its side, in meters"
- apart: number = 1.1, shown: "How far apart the joints are, in meters"
- color: text = "#3f7f78", shown: "The color of the pipe"

## Steps
- round = tube(curve: path, radius: radius, end_radius: radius, sides: 20)
- pipe = paint(shape: round, color: color)
- places = points along(curve: path, apart: apart, upright: false)
- plate = bevel(shape: cylinder(radius: radius * 1.5, top: radius * 1.5, height: 0.05, sides: 20), width: 0.008)
- pair = join shapes(shape_1: transform(shape: plate, move: [0, 0.03, 0]), shape_2: transform(shape: plate, move: [0, -0.03, 0]))
- bolts = place copies(points: points along(curve: circle(radius: radius * 1.28, sides: 6), apart: radius * 1.28), shape_1: cylinder(radius: 0.018, top: 0.018, height: 0.15, sides: 6))
- joint = join shapes(shape_1: paint(shape: pair, color: mix colors(a: color, b: "#1a1f22", part: 0.55)), shape_2: paint(shape: bolts, color: "#c9ccd1"))
- joints = place copies(points: places, shape_1: transform(shape: joint, turn: [90, 0, 0]))
- result(shape: join shapes(shape_1: pipe, shape_2: joints))
