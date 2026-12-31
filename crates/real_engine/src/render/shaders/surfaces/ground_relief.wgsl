// Ground that looks deep close up (parallax). WebGL leaves out what stands between
// `relief{` and `}relief`.

// The height that lies where the mesh is.
const RELIEF_EVEN: f32 = 0.35;

// Everything around one pixel that takes long to find, so that the many looks
// at the height there only have to measure how far it is.
struct GroundNear {
    middle: vec2<f32>,
    turf: f32,
    laid: f32,
    border: GroundEdge,
    // Cracks and pebbles, or the stones of a paved road: places and a number.
    cracks: array<vec3<f32>, 9>,
    pebbles: array<vec3<f32>, 9>,
    crack_shift: f32,
    crack_deep: f32,
    // How much of the bare earth is not covered by a road.
    open: f32,
    // Where the stones along the border are, two before and two after, for both
    // rows, and their numbers.
    first_row: vec4<f32>,
    first_number: vec4<f32>,
    second_row: vec4<f32>,
    second_number: vec4<f32>,
};

var<private> near: GroundNear;

fn cells_around(p: vec2<f32>) -> array<vec3<f32>, 9> {
    var found: array<vec3<f32>, 9>;
    let cell = floor(p);
    for (var i = 0; i < 9; i++) {
        let c = cell + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
        found[i] = vec3<f32>(c + cell_point(c), hash2(c + 91.7));
    }
    return found;
}

struct RowNear {
    places: vec4<f32>,
    numbers: vec4<f32>,
};

// The stones along a border that lie around a place, two before and two after.
fn row_around(world: vec2<f32>, edge: GroundEdge, row: f32, spacing: f32) -> RowNear {
    let along = vec2<f32>(-edge.out.y, edge.out.x);
    let shift = row * 17.31;
    let cell = floor(world / spacing);
    var found: RowNear;
    found.places = vec4<f32>(-spacing * 3.0, -spacing * 1.5, spacing * 1.5, spacing * 3.0);
    found.numbers = vec4<f32>(0.5);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let c = cell + vec2<f32>(f32(x), f32(y));
            let offset = (c + 0.5 + (cell_point(c + shift) - 0.5) * 0.7) * spacing - world;
            if abs(dot(offset, edge.out) + edge.far) > spacing * 0.5 {
                continue;
            }
            let t = dot(offset, along);
            let number = hash2(c + shift + 5.1);
            if t <= 0.0 {
                if t > found.places.y {
                    found.places = vec4<f32>(found.places.y, t, found.places.zw);
                    found.numbers = vec4<f32>(found.numbers.y, number, found.numbers.zw);
                } else if t > found.places.x {
                    found.places.x = t;
                    found.numbers.x = number;
                }
            } else if t < found.places.z {
                found.places = vec4<f32>(found.places.xy, t, found.places.z);
                found.numbers = vec4<f32>(found.numbers.xy, number, found.numbers.z);
            } else if t < found.places.w {
                found.places.w = t;
                found.numbers.w = number;
            }
        }
    }
    return found;
}

// Stones in a row along a border, some way from where they were looked for: X is
// how far this place is from the middle of its stone towards the next one, 0 to
// 1, Y a number for the stone, and Z its length in meters.
fn stone_near(places: vec4<f32>, numbers: vec4<f32>, moved: f32) -> vec3<f32> {
    let t = places - moved;
    var before = vec2<f32>(t.y, numbers.y);
    var after = vec2<f32>(t.z, numbers.z);
    if t.y > 0.0 {
        before = vec2<f32>(t.x, numbers.x);
        after = vec2<f32>(t.y, numbers.y);
    } else if t.z <= 0.0 {
        before = vec2<f32>(t.z, numbers.z);
        after = vec2<f32>(t.w, numbers.w);
    }
    let span = max(after.x - before.x, 0.001);
    if -before.x < after.x {
        return vec3<f32>(abs(before.x) * 2.0 / span, before.y, span);
    }
    return vec3<f32>(abs(after.x) * 2.0 / span, after.y, span);
}

// Fills in `near`.
fn find_near(g: GroundView, middle: vec2<f32>, turf: f32, laid: f32) {
    near.middle = middle;
    near.turf = turf;
    near.laid = laid;
    let kind = ground_border();
    let width = max(material.extra.z, 0.02);
    near.border = border_from(g, middle);
    if kind > 0.5 && laid > 0.01 {
        if kind < EDGE_COBBLES + 0.5 && abs(near.border.far) < width * 1.5 {
            let cobbles = kind > EDGE_COBBLES - 0.5;
            let spacing = select(width * 1.05, width * 0.8, cobbles);
            let first = row_around(middle, near.border, 0.0, spacing);
            near.first_row = first.places;
            near.first_number = first.numbers;
            if cobbles {
                let second = row_around(middle, near.border, 1.0, spacing);
                near.second_row = second.places;
                near.second_number = second.numbers;
            }
        }
    }
    let road = ground_road();
    if turf < 1.0 || near.border.far < width * 1.3 {
        let p = middle / max(material.params.x, 0.05);
        if road > 0.5 && laid >= 0.5 {
            if abs(road - ROAD_COBBLES) < 0.5 {
                near.cracks = cells_around(middle * 4.2);
            } else if abs(road - ROAD_GRAVEL) < 0.5 {
                near.cracks = cells_around(middle * 13.0);
            }
        } else {
            near.crack_shift = fbm(p * 2.6) * 0.5;
            near.open = 1.0 - select(0.0, smoothstep(0.1, 0.45, laid), road > 0.5);
            near.crack_deep = 0.5 * smoothstep(0.35, 0.6, fbm(p * 0.7 + 9.0)) * near.open;
            near.cracks = cells_around(p * 1.3 + near.crack_shift);
            var pebbles = cells_around(p * PEBBLE_CELLS);
            for (var i = 0; i < 9; i++) {
                let pebble = pebbles[i];
                // The view does not get to those further away.
                let there = pebble.xy / PEBBLE_CELLS;
                let cracks_there = stones_near(there * 1.3 + fbm(there * 2.6) * 0.5);
                let is_there = distance(pebble.xy, p * PEBBLE_CELLS) <= 0.8
                    && pebble_fits(there, pebble.z, cracks_there.y - cracks_there.x);
                // As a whole: the older compiler of Direct3D cannot set a part of it.
                pebbles[i] = vec3<f32>(pebble.xy, select(0.0, pebble.z, is_there));
            }
            near.pebbles = pebbles;
        }
    }
}

// The height of `ground_look`, without grains too small to hide anything.
fn near_height(at: vec2<f32>) -> f32 {
    let p = at / max(material.params.x, 0.05);
    let moved = at - near.middle;
    let far = near.border.far + dot(moved, near.border.out);
    let width = max(material.extra.z, 0.02);
    let across = far * 2.0 / width;
    let in_band = ground_border() > 0.5 && abs(across) < BAND_END;
    let turf = near.turf;
    var tuft = 0.0;
    if turf > 0.0 || (in_band && far > -0.3) {
        let q = p * 3.0;
        let stroke_a = noise(vec2<f32>(dot(q, vec2<f32>(0.8, 0.6)) * 2.2, dot(q, vec2<f32>(-0.6, 0.8)) * 9.0));
        let stroke_b = noise(vec2<f32>(dot(q, vec2<f32>(-0.5, 0.87)) * 2.2, dot(q, vec2<f32>(-0.87, -0.5)) * 11.0) + 13.0);
        tuft = clamp(stroke_a * 0.5 + stroke_b * 0.4 + noise(p * 33.0) * 0.25 - 0.08, 0.0, 1.0);
    }
    var ground = 0.06;
    if turf < 1.0 || in_band {
        let road = ground_road();
        let is_road = road > 0.5 && near.laid >= 0.5;
        // The points that `find_near` looked for.
        var q = p * 1.3 + near.crack_shift;
        if is_road {
            q = at * select(4.2, 13.0, abs(road - ROAD_GRAVEL) < 0.5);
        }
        let stones = stones_near(q);
        let gap = stones.y - stones.x;
        if is_road {
            if abs(road - ROAD_COBBLES) < 0.5 {
                ground = smoothstep(0.05, 0.16, gap) * 0.35 + smoothstep(0.0, 0.34, gap) * 1.1 + 0.04;
            } else if abs(road - ROAD_GRAVEL) < 0.5 {
                ground = (1.0 - smoothstep(0.1, 0.55, stones.x)) * 0.95;
            } else if abs(road - ROAD_SAND) < 0.5 {
                ground = (sin((at.x * 0.8 + at.y * 0.6) * 24.0 + fbm(at * 1.6) * 14.0) * 0.5 + 0.5) * 0.35 + 0.06;
            } else if abs(road - ROAD_SNOW) < 0.5 {
                ground = fbm(at * 3.0) * 1.4 + 0.06;
            }
            // It sinks into the earth where it ends, or there would be a wall.
            ground = mix(0.3, ground, smoothstep(0.5, 1.0, near.laid));
        } else {
            // Wider than it is painted, or the view would step over it.
            let crack = 1.0 - smoothstep(0.0, 0.11, gap);
            let stone = pebble_near(p * PEBBLE_CELLS);
            let is_stone = step(0.0001, stone.y) * near.open;
            let size = mix(0.12, 0.30, fract(stone.y * 7.31));
            let inside = stone.x / size;
            ground = 0.3 + is_stone * (1.0 - smoothstep(0.82, 1.0, inside)) * sqrt(max(1.0 - inside * inside, 0.0)) * 0.65
                - crack * near.crack_deep;
            // Nothing is looked for below zero.
            ground = max(ground, 0.0);
        }
    }
    let height = mix(ground, tuft * TURF_HIGH, turf);
    if !in_band {
        return height;
    }
    let kind = ground_border();
    let wobble = (noise(at * 3.1) - 0.5) * width * 0.4;
    let cut = smoothstep(-0.012, 0.012, far + (tuft - 0.4) * 0.09 + wobble * 0.3);
    var top = 0.0;
    var cover = 0.0;
    if kind < EDGE_COBBLES + 0.5 {
        let cobbles = kind > EDGE_COBBLES - 0.5;
        let rows = select(1.0, 2.0, cobbles);
        let place = (across * 0.5 + 0.5) * rows;
        let row = clamp(floor(place), 0.0, rows - 1.0);
        let along = dot(moved, vec2<f32>(-near.border.out.y, near.border.out.x));
        let second = row > 0.5;
        let found = stone_near(
            select(near.first_row, near.second_row, second),
            select(near.first_number, near.second_number, second), along);
        let loose = select(1.0, 0.0, cobbles);
        let sway = (fract(found.y * 7.7) - 0.5) * 0.35 * loose;
        let thick = mix(1.0, mix(0.65, 1.0, fract(found.y * 5.3)), loose);
        let v = abs((place - row) * 2.0 - 1.0 + sway) / thick;
        let power = mix(7.0, 2.4, loose);
        let round = pow(pow(found.x, power) + pow(v, power), 1.0 / power);
        let gap = select(0.88, 0.92, cobbles);
        cover = (1.0 - smoothstep(gap - 0.04, gap + 0.04, round)) * step(0.0, place) * step(place, rows);
        top = 0.56 + sqrt(max(1.0 - round * round * 0.95, 0.0)) * 1.5;
    } else if kind < EDGE_GRASS + 0.5 {
        let blade = edge_blade(at, near.border.out, far).y;
        // Tips lie on the path and rise from there. Upright ones are so thin
        // that the view would miss some of them, which looks like dots.
        cover = smoothstep(-0.04, 0.12, far + width * (blade * 1.3 - 0.85)) * (1.0 - smoothstep(width * 0.5, width * 1.2, far));
        top = grass_lies(ground, tuft, far);
    } else {
        let patches = fbm(at * 2.6 + 4.0) * 0.55 + noise(at * 11.0) * 0.25 + noise(at * 37.0) * 0.2;
        let inside = 1.0 - abs(far + wobble) * 2.0 / width;
        let through = select(patches, tuft * 0.75 + patches * 0.25, far > 0.0);
        cover = smoothstep(-0.1, 0.1, inside + (patches - 0.5) * 1.1 - (through - 0.45) * 0.9);
        top = 0.25 * cover + 0.15;
        if abs(kind - EDGE_SNOW) < 0.5 {
            top += fbm(at * 3.0) * 1.4;
        }
    }
    let painted = near.laid * near.border.sure * (1.0 - smoothstep(BAND_END - 0.4, BAND_END, abs(across)));
    return mix(height, mix(mix(ground, 0.2 + tuft * TURF_HIGH, cut), top, cover), painted);
}

// How far the nearest two points of `near.cracks` are.
fn stones_near(p: vec2<f32>) -> vec2<f32> {
    var found = vec2<f32>(64.0);
    for (var i = 0; i < 9; i++) {
        let offset = near.cracks[i].xy - p;
        let d = dot(offset, offset);
        found = vec2<f32>(min(found.x, d), min(found.y, max(found.x, d)));
    }
    return sqrt(found);
}

// How far the nearest pebble is, and its number.
fn pebble_near(p: vec2<f32>) -> vec2<f32> {
    var best = vec2<f32>(64.0, 0.0);
    for (var i = 0; i < 9; i++) {
        let offset = near.pebbles[i].xy - p;
        let d = dot(offset, offset);
        best = select(best, vec2<f32>(d, near.pebbles[i].z), d < best.x);
    }
    return vec2<f32>(sqrt(best.x), best.y);
}

// How the view goes over the ground on the way down, for each unit of height.
// `rise` is how many meters that unit is.
fn view_slide(view: vec3<f32>, n: vec3<f32>, rise: f32) -> vec2<f32> {
    return view.xz * rise / max(-dot(view, n), 0.03);
}

// How far the view may go over the ground before it leaves the stones that
// `find_near` knows, which are those one cell around.
fn view_reach(turf: f32, laid: f32) -> f32 {
    let on_gravel = abs(ground_road() - ROAD_GRAVEL) < 0.5 && laid >= 0.5 && turf < 1.0;
    return select(0.32, 0.11, on_gravel);
}

// What the bumps of the ground do to one pixel.
struct GroundHit {
    // Where the view really meets the ground, and the height there.
    at: vec2<f32>,
    height: f32,
    // How much higher it is a little along X and along Z.
    rises: vec2<f32>,
    // How much sun gets there past the bumps around it.
    sun: f32,
};

// Goes down along the view until it is below the height there, then looks to
// the sides, and up to the sun. All of it is one loop that asks for the height
// in one place: every place more where a shader does that makes it many seconds
// slower to start in browsers.
fn ground_hit(start: vec2<f32>, slide: vec2<f32>, top: f32, n: vec3<f32>, rise: f32, aside: f32) -> GroundHit {
    // The further the view goes over the ground, the more it could step over.
    let steps = i32(globals.relief.x * mix(0.5, 1.9, clamp(length(slide) * top / 0.32, 0.0, 1.0)));
    let first = start - slide * (top - RELIEF_EVEN);
    let up = dot(globals.sun_direction.xyz, n);
    let sun_way = globals.sun_direction.xz * rise / max(up, 0.25);
    let sun_steps = select(0, i32(globals.relief.y), up > 0.05);
    var hit: GroundHit;
    hit.at = first + slide * top;
    hit.sun = 1.0;
    var covered = 0.0;
    // The last place above the ground: how far down the view, and how high above.
    var above = vec2<f32>(0.0, top);
    var below = above;
    // 0: down the view, 1: closer between two steps, 2 to 4: the height where it
    // ends and beside it, 5 and more: to the sun.
    var part = 0;
    var closer = 0;
    var step = 1;
    var t = 1.0 / f32(steps);
    var level = 0.0;
    for (var i = 0; i < 64; i++) {
        var place = first + slide * top * t;
        if part == 2 {
            place = hit.at;
        } else if part == 3 {
            place = hit.at + vec2<f32>(aside, 0.0);
        } else if part == 4 {
            place = hit.at + vec2<f32>(0.0, aside);
        } else if part > 4 {
            let far = f32(part - 4) / f32(sun_steps);
            // Short steps first.
            level = max(top - hit.height, 0.0) * far * far + 0.06;
            place = hit.at + sun_way * level;
        }
        let height = near_height(place);
        if part < 2 {
            let left = top * (1.0 - t) - height;
            if left > 0.0 && part == 0 {
                above = vec2<f32>(t, left);
                step++;
                t = f32(step) / f32(steps);
                part = select(0, 2, step > steps);
            } else {
                // Between the last two steps, and closer with one more look.
                if left > 0.0 {
                    above = vec2<f32>(t, left);
                } else {
                    below = vec2<f32>(t, left);
                }
                let guess = mix(above.x, below.x, above.y / max(above.y - below.y, 0.0001));
                hit.at = first + slide * top * guess;
                t = guess;
                closer++;
                part = select(1, 2, closer > 3);
            }
            continue;
        }
        if part == 2 {
            hit.height = height;
        } else if part == 3 {
            hit.rises.x = height - hit.height;
        } else if part == 4 {
            hit.rises.y = height - hit.height;
        } else {
            covered = max(covered, (height - hit.height - level) * 2.5);
        }
        part++;
        if part > 4 + sun_steps {
            break;
        }
    }
    // Blades let some light through, and only stones make a dark shadow.
    hit.sun = 1.0 - smoothstep(0.0, mix(1.0, 1.6, near.turf), covered) * mix(0.85, 0.35, near.turf);
    return hit;
}
