# Stone wall

## Variables
- path: curve = [[-2.5, 0, 0], [0, 0, 0.5], [2.5, 0, 0]], shown: "Where the wall goes. Drag its points in the scene"
- height: number = 1, shown: "How high the wall is, in meters"
- seed: number = 1, shown: "Another number gives other stones"
- color: text = "#9a948a", shown: "The color of the stones"

## Steps
- row = height / 4
- block = subdivide(shape: box(size: [0.42, row * 1.12, 0.52]), steps: 2)
- soft = bevel(shape: box(size: [0.42, row * 1.06, 0.52]), width: 0.05, steps: 2)
- first = noise(shape: smooth(shape: block, steps: 2), strength: 0.05, size: 0.35, seed: seed)
- second = noise(shape: soft, strength: 0.06, size: 0.4, seed: seed + 1)
- third = noise(shape: transform(shape: smooth(shape: block, steps: 1), size: [0.95, 1, 0.9]), strength: 0.06, size: 0.3, seed: seed + 2)
- a = points along(curve: move curve(curve: path, move: [0, row * 0.5, 0]), apart: 0.5)
- b = points along(curve: move curve(curve: path, move: [0, row * 1.5, 0]), apart: 0.44)
- c = points along(curve: move curve(curve: path, move: [0, row * 2.5, 0]), apart: 0.53)
- d = points along(curve: move curve(curve: path, move: [0, row * 3.5, 0]), apart: 0.46)
- row a = place copies(points: store on points(points: vary points(points: a, turn: [3, 6, 3], smallest: 0.96, largest: 1.08, seed: seed), name: "tone", value: random each(seed: seed)), shape_1: first, shape_2: second, shape_3: third, seed: seed)
- row b = place copies(points: store on points(points: vary points(points: b, turn: [3, 6, 3], smallest: 0.94, largest: 1.05, seed: seed + 1), name: "tone", value: random each(seed: seed + 1)), shape_1: first, shape_2: second, shape_3: third, seed: seed + 1)
- row c = place copies(points: store on points(points: vary points(points: c, turn: [3, 6, 3], smallest: 0.96, largest: 1.08, seed: seed + 2), name: "tone", value: random each(seed: seed + 2)), shape_1: first, shape_2: second, shape_3: third, seed: seed + 2)
- row d = place copies(points: store on points(points: vary points(points: d, turn: [6, 10, 6], smallest: 0.9, largest: 1.1, seed: seed + 3), name: "tone", value: random each(seed: seed + 3)), shape_1: first, shape_2: second, shape_3: third, seed: seed + 3)
- stones = paint(shape: join shapes(shape_1: row a, shape_2: row b, shape_3: row c, shape_4: row d), color: mix colors(a: color, b: "#4d4a45", part: stored number(name: "tone") * 0.7))
- gaps = paint(shape: sweep(outline: rectangle(width: 0.26, height: height * 0.9), along: move curve(curve: path, move: [0, height * 0.45, 0])), color: "#2c2a27")
- result(shape: join shapes(shape_1: stones, shape_2: gaps))
