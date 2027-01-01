# Round tower

## Variables
- radius: number = 1.5, shown: "From the middle to the wall, in meters"
- rows: number = 12, shown: "How many rows of stones the tower has"
- seed: number = 1, shown: "Another number gives other stones"
- color: text = "#a39a8a", shown: "The color of the stones"

## Steps
- size = 0.36
- height = rows * size
- around = circle(radius: radius, sides: 32)
- block = subdivide(shape: box(size: [0.4, size * 1.04, 0.62]), steps: 2)
- first = noise(shape: smooth(shape: block, steps: 1), strength: 0.05, size: 0.4, seed: seed)
- second = noise(shape: bevel(shape: box(size: [0.4, size, 0.6]), width: 0.04, steps: 2), strength: 0.05, size: 0.4, seed: seed + 1)
- ring places = store on points(points: vary points(points: points along(curve: around, apart: 0.58), turn: [2, 3, 2], smallest: 0.97, largest: 1.05, seed: seed), name: "tone", value: random each(seed: seed + 3))
- ring = place copies(points: ring places, shape_1: first, shape_2: second, seed: seed)
- levels = vary points(points: row(count: rows, step: [0, size, 0], from: [0, size / 2, 0]), turn: [0, 180, 0], seed: seed + 5)
- walls = place copies(points: levels, shape_1: ring)
- crown = place copies(points: store on points(points: points along(curve: circle(radius: radius + 0.16, sides: 32), apart: 0.55), name: "tone", value: random each(high: 0.5, seed: seed + 7)), shape_1: bevel(shape: box(size: [0.42, 0.24, 0.6]), width: 0.03))
- teeth = place copies(points: store on points(points: points along(curve: circle(radius: radius + 0.16, sides: 32), apart: 1.05), name: "tone", value: random each(high: 0.5, seed: seed + 8)), shape_1: noise(shape: bevel(shape: box(size: [0.36, 0.5, 0.58]), width: 0.04), strength: 0.03, size: 0.4, seed: seed + 2))
- top = join shapes(shape_1: transform(shape: crown, move: [0, height + 0.1, 0]), shape_2: transform(shape: teeth, move: [0, height + 0.44, 0]))
- stones = paint(shape: join shapes(shape_1: walls, shape_2: top), color: mix colors(a: color, b: "#57524a", part: stored number(name: "tone") * 0.75))
- inside = paint(shape: transform(shape: cylinder(radius: radius - 0.05, top: radius - 0.05, height: height, sides: 24), move: [0, height / 2, 0]), color: "#35322d")
- front = 0 - radius - 0.22
- door = paint(shape: transform(shape: bevel(shape: box(size: [0.9, 1.7, 0.2]), width: 0.03), move: [0, 0.85, front]), color: "#6b4325")
- beam = bevel(shape: box(size: [0.2, 1.85, 0.3]), width: 0.03)
- frame = join shapes(shape_1: transform(shape: beam, move: [0.54, 0.92, front]), shape_2: transform(shape: beam, move: [-0.54, 0.92, front]), shape_3: transform(shape: bevel(shape: box(size: [1.5, 0.24, 0.36]), width: 0.04), move: [0, 1.92, front]))
- gate = join shapes(shape_1: door, shape_2: paint(shape: frame, color: mix colors(a: color, b: "#ffffff", part: 0.25)))
- result(shape: join shapes(shape_1: stones, shape_2: inside, shape_3: gate))
