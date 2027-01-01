# Stairs

## Variables
- steps: number = 10, shown: "How many steps there are"
- width: number = 1.6, shown: "How wide the steps are, in meters"
- rise: number = 0.18, shown: "How much higher each step is, in meters"
- depth: number = 0.3, shown: "How far each step goes on, in meters"
- color: text = "#a5683a", shown: "The color of the wood"

## Steps
- far = (steps - 1) * depth
- high = steps * rise
- places = row(count: steps, step: [0, rise, 0 - depth], from: [0, rise - 0.04, 0])
- toned = store on points(points: places, name: "tone", value: random each(high: 0.35, seed: 4))
- board = bevel(shape: box(size: [width, 0.08, depth + 0.06]), width: 0.018, steps: 2)
- treads = paint(shape: place copies(points: toned, shape_1: board), color: mix colors(a: color, b: "#5a3319", part: stored number(name: "tone")))
- way = line(from: [0, rise * 0.45, 0.04], to: [0, high - rise * 0.55, 0 - far - 0.04])
- beam = sweep(outline: rectangle(width: 0.07, height: 0.26), along: way)
- side = width / 2 - 0.1
- beams = paint(shape: join shapes(shape_1: transform(shape: beam, move: [side, 0, 0]), shape_2: transform(shape: beam, move: [0 - side, 0, 0])), color: "#4a2c17")
- pole = put on ground(shape: bevel(shape: box(size: [0.06, 0.9, 0.06]), width: 0.012))
- every second = row(count: steps / 2 + 0.25, step: [0, rise * 2, 0 - depth * 2], from: [0, rise, 0])
- poles = place copies(points: every second, shape_1: pole)
- rail = bevel(shape: sweep(outline: rectangle(width: 0.09, height: 0.07), along: line(from: [0, rise * 0.7 + 0.92, 0.15], to: [0, high + rise * 0.1 + 0.92, 0 - far - 0.1])), width: 0.02, steps: 2)
- railing = paint(shape: join shapes(shape_1: poles, shape_2: rail), color: "#5e381d")
- edge = width / 2 - 0.06
- result(shape: join shapes(shape_1: treads, shape_2: beams, shape_3: transform(shape: railing, move: [edge, 0, 0]), shape_4: transform(shape: railing, move: [0 - edge, 0, 0])))
