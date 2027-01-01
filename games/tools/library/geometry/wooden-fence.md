# Wooden fence

## Variables
- path: curve = [[-3, 0, 0], [0, 0, 0.6], [3, 0, 0]], shown: "Where the fence goes. Drag its points in the scene"
- height: number = 1.1, shown: "How high the posts are, in meters"
- apart: number = 1.2, shown: "How far apart the posts stand, in meters"
- color: text = "#9a6a3c", shown: "The color of the wood"

## Steps
- places = points along(curve: path, apart: apart)
- uneven = vary points(points: places, turn: [2, 10, 2], smallest: 0.95, largest: 1.05, seed: 3)
- toned = store on points(points: uneven, name: "tone", value: random each(low: 0, high: 0.45, seed: 5))
- post = put on ground(shape: bevel(shape: box(size: [0.14, height, 0.14]), width: 0.02))
- cap = transform(shape: cylinder(radius: 0.13, top: 0, height: 0.1, sides: 4), move: [0, height + 0.05, 0], turn: [0, 45, 0])
- posts = place copies(points: toned, shape_1: join shapes(shape_1: post, shape_2: cap))
- wood = paint(shape: posts, color: mix colors(a: color, b: "#3d2817", part: stored number(name: "tone")))
- board = rectangle(width: 0.045, height: 0.13)
- upper = sweep(outline: board, along: move curve(curve: path, move: [0, height * 0.78, 0]))
- lower = sweep(outline: board, along: move curve(curve: path, move: [0, height * 0.38, 0]))
- boards = paint(shape: bevel(shape: join shapes(shape_1: upper, shape_2: lower), width: 0.012), color: mix colors(a: color, b: "#ffffff", part: 0.12))
- result(shape: join shapes(shape_1: wood, shape_2: boards))
