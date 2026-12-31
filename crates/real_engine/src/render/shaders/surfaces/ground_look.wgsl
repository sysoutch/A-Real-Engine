// What ground is made of at a place: turf, earth, pebbles, roads and the edges of
// paths.

// The nearest of the random points in cells: x is the distance to it, y a
// number that differs for every point.
fn nearest_point(p: vec2<f32>) -> vec2<f32> {
    return nearest_two(p).xz;
}

// Both of the above from one search: how far the nearest point is and the one
// after it, and a number for the nearest.
fn nearest_two(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    var found = vec2<f32>(64.0);
    var best = cell;
    for (var i = 0; i < 9; i++) {
        let c = cell + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
        let offset = c + cell_point(c) - p;
        let d = dot(offset, offset);
        if d < found.x {
            found = vec2<f32>(d, found.x);
            best = c;
        } else {
            found.y = min(found.y, d);
        }
    }
    return vec3<f32>(sqrt(found), hash2(best + 91.7));
}

// Whether a pebble may lie on the earth there: not where a crack passes, which
// would seem to go through it. `gap` is how far the next crack is.
fn pebble_fits(p: vec2<f32>, number: f32, gap: f32) -> bool {
    return number >= 1.0 - 0.3 * clamp(material.params.z, 0.0, 3.0)
        && (gap > 0.36 || fbm(p * 0.7 + 9.0) < 0.35);
}

const PEBBLE_CELLS: f32 = 3.4;

// `nearest_point` for pebbles, with the number 0 where none lies.
fn nearest_pebble(p: vec2<f32>) -> vec2<f32> {
    let cell = floor(p);
    var best = vec3<f32>(cell, 64.0);
    for (var i = 0; i < 9; i++) {
        let c = cell + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
        let offset = c + cell_point(c) - p;
        best = select(best, vec3<f32>(c, dot(offset, offset)), dot(offset, offset) < best.z);
    }
    let number = hash2(best.xy + 91.7);
    let there = (best.xy + cell_point(best.xy)) / PEBBLE_CELLS;
    let gap = cracks(there * 1.3 + fbm(there * 2.6) * 0.5);
    // The largest is 0.3 wide, with a dark rim.
    let far = sqrt(best.z);
    return vec2<f32>(far, select(0.0, number, far < 0.5 && pebble_fits(there, number, gap)));
}

// Edges of paths, painted into the ground. The numbers are those of
// `PathEdge::number`.
const EDGE_STONES: f32 = 1.0;
const EDGE_COBBLES: f32 = 2.0;
const EDGE_GRASS: f32 = 3.0;
const EDGE_DIRT: f32 = 4.0;
const EDGE_SNOW: f32 = 5.0;

// What roads are made of. The numbers are those of `Road::number`.
const ROAD_EARTH: f32 = 0.0;
const ROAD_CONCRETE: f32 = 1.0;
const ROAD_ASPHALT: f32 = 2.0;
const ROAD_COBBLES: f32 = 3.0;
const ROAD_GRAVEL: f32 = 4.0;
const ROAD_SAND: f32 = 5.0;
const ROAD_SNOW: f32 = 6.0;
const ROAD_ICE: f32 = 7.0;

// What the material shows. In browsers each kind of ground has a program that knows
// it already, or they would translate all of the others with it.
fn ground_has_image() -> bool {
    if KNOWS_GROUND {
        return (PARTS & 64u) != 0u;
    }
    return material.options.w > 0.5;
}

fn ground_path() -> f32 {
    if KNOWS_GROUND {
        return f32((PARTS >> 7u) & 3u);
    }
    return material.emissive.x;
}

fn ground_border() -> f32 {
    if KNOWS_GROUND {
        return f32((PARTS >> 9u) & 7u);
    }
    return material.extra.y;
}

fn ground_road() -> f32 {
    if KNOWS_GROUND {
        return f32((PARTS >> 12u) & 7u);
    }
    return material.extra.w;
}

// One color for each, for the low-poly style.
fn road_plain(kind: f32) -> vec3<f32> {
    if kind < ROAD_CONCRETE + 0.5 { return vec3<f32>(0.36, 0.355, 0.335); }
    if kind < ROAD_ASPHALT + 0.5 { return vec3<f32>(0.055, 0.057, 0.063); }
    if kind < ROAD_COBBLES + 0.5 { return vec3<f32>(0.19, 0.185, 0.18); }
    if kind < ROAD_GRAVEL + 0.5 { return vec3<f32>(0.27, 0.25, 0.22); }
    if kind < ROAD_SAND + 0.5 { return vec3<f32>(0.62, 0.45, 0.25); }
    if kind < ROAD_SNOW + 0.5 { return vec3<f32>(0.82, 0.88, 0.97); }
    return vec3<f32>(0.25, 0.55, 0.75);
}

struct RoadLook {
    color: vec3<f32>,
    height: f32,
    gloss: f32,
};

// How much ground a pixel covers, in meters.
var<private> pixel_wide: f32 = 0.0;

// A line around the places where `far` is 0. One that is thinner than a pixel
// gets as wide as that and fainter, or it would break into dots.
fn thin_line(far: f32, wide: f32, scale: f32) -> f32 {
    let shown = max(wide, pixel_wide * scale * 2.5);
    return (1.0 - smoothstep(0.0, shown, far)) * wide / shown;
}

fn snow_look(at: vec2<f32>, speck: f32) -> RoadLook {
    var look: RoadLook;
    let drift = fbm(at * 3.0);
    look.color = mix(vec3<f32>(0.64, 0.74, 0.92), vec3<f32>(0.9, 0.94, 1.0), smoothstep(0.25, 0.65, drift));
    look.height = drift * 1.4 + speck * 0.12;
    return look;
}

fn ice_place(at: vec2<f32>) -> vec2<f32> {
    return at * 1.9 + fbm(at * 2.2) * 0.5;
}

fn ice_look(at: vec2<f32>, gap: f32, broad: f32) -> RoadLook {
    var look: RoadLook;
    let line = 1.0 - smoothstep(0.0, 0.035, gap);
    look.color = mix(vec3<f32>(0.12, 0.38, 0.60), vec3<f32>(0.38, 0.70, 0.88), fbm(at * 1.4 + 2.0));
    look.color = mix(look.color, vec3<f32>(0.85, 0.95, 1.0), line * 0.7);
    look.height = line * 0.12 + broad * 0.2;
    look.gloss = 1.0;
    return look;
}

fn road_look(kind: f32, at: vec2<f32>) -> RoadLook {
    var look: RoadLook;
    look.color = road_plain(kind);
    look.height = 0.0;
    look.gloss = 0.0;
    let speck = noise(at * 55.0) * 0.55 + noise(at * 21.0) * 0.45;
    let broad = fbm(at * 0.8 + 11.0);
    // Stones, or what lies between cracks. All roads share one search, or
    // browsers would take many seconds longer to start.
    var q = at * 4.2;
    if kind < ROAD_CONCRETE + 0.5 {
        q = at * 0.9 + fbm(at * 2.4) * 0.6;
    } else if kind < ROAD_ASPHALT + 0.5 {
        q = at * 1.2 + fbm(at * 3.0) * 0.5;
    } else if kind > ROAD_SNOW + 0.5 {
        q = ice_place(at);
    } else if kind > ROAD_COBBLES + 0.5 {
        q = at * 13.0;
    }
    let stone = nearest_two(q);
    let gap = stone.y - stone.x;
    // Smaller ones between them.
    let small = nearest_point(select(at * 27.0 + 7.0, at * 34.0, kind < ROAD_ASPHALT + 0.5));
    if kind < ROAD_EARTH + 0.5 {
        look.color = material.color2.rgb * mix(0.7, 1.1, speck);
        look.height = speck * 0.15;
    } else if kind < ROAD_CONCRETE + 0.5 {
        // Poured in slabs, with worn joints, stains and a crack here and there.
        let slab = abs(fract(at / 2.2) - 0.5) * 2.2;
        let joint = 1.1 - max(slab.x, slab.y) + (noise(at * 14.0) - 0.5) * 0.02;
        let open = 1.0 - smoothstep(0.012, 0.035, joint);
        let tone = hash2(floor(at / 2.2) + 3.0);
        let split = thin_line(gap, 0.022, 0.9)
            * smoothstep(0.5, 0.62, fbm(at * 0.45 + 30.0));
        look.color *= mix(0.86, 1.1, speck) * mix(0.78, 1.12, broad) * mix(0.92, 1.06, tone);
        look.color *= 1.0 - 0.65 * max(open, split);
        look.height = speck * 0.12 - max(open, split) * 0.8;
    } else if kind < ROAD_ASPHALT + 0.5 {
        let chip = 1.0 - smoothstep(0.2, 0.45, small.x);
        let split = thin_line(gap, 0.03, 1.2)
            * smoothstep(0.48, 0.6, fbm(at * 0.5 + 17.0));
        look.color *= mix(0.75, 1.3, broad) * mix(0.85, 1.9, chip * small.y) * (1.0 - split * 0.6);
        look.height = chip * 0.28 - split * 0.7;
    } else if kind < ROAD_COBBLES + 0.5 {
        let face = smoothstep(0.05, 0.16, gap);
        let bulge = smoothstep(0.0, 0.34, gap);
        look.color *= mix(0.7, 1.4, stone.z) * mix(0.85, 1.12, speck) * mix(0.8, 1.1, bulge);
        look.color = mix(material.color2.rgb * mix(0.4, 0.7, speck), look.color, face);
        look.height = face * 0.35 + bulge * 1.1 + speck * 0.08;
    } else if kind < ROAD_GRAVEL + 0.5 {
        let big_dome = 1.0 - smoothstep(0.1, 0.55, stone.x);
        let small_dome = 1.0 - smoothstep(0.1, 0.55, small.x);
        let is_big = step(small_dome * 0.7, big_dome) ;
        let tone = select(small.y, stone.z, is_big > 0.5);
        let dome = max(big_dome, small_dome * 0.7);
        look.color *= mix(0.6, 1.5, tone) * mix(0.45, 1.12, dome) * mix(0.9, 1.1, speck);
        look.height = dome * 0.95;
    } else if kind < ROAD_SAND + 0.5 {
        let drift = sin((at.x * 0.8 + at.y * 0.6) * 24.0 + fbm(at * 1.6) * 14.0) * 0.5 + 0.5;
        look.color *= mix(0.86, 1.08, speck) * mix(0.9, 1.06, drift) * mix(0.88, 1.08, broad);
        look.height = drift * 0.35 + speck * 0.12;
    } else if kind < ROAD_SNOW + 0.5 {
        look = snow_look(at, speck);
    } else {
        look = ice_look(at, gap, broad);
    }
    return look;
}

// Grows from bare earth to turf, with the border where it is zero.
fn ground_kind(uv: vec2<f32>, p: vec2<f32>) -> f32 {
    if ground_has_image() {
        let seen = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb * material.color.rgb;
        // Limits keep strong greens from pushing the border around.
        return clamp(seen.g / max(seen.r, 0.001) - 0.62, -0.12, 0.12);
    }
    return 0.92 - material.params.w * 2.0 - (fbm(p * 0.33 + 3.0) - 0.5) * 2.0;
}

// Moves on the color image, but not out at its side, where another piece of
// ground may go on.
fn ground_uv(uv: vec2<f32>, move_by: vec2<f32>) -> vec2<f32> {
    let half_texel = 0.5 / vec2<f32>(textureDimensions(color_texture));
    let first = floor(uv);
    return clamp(uv + move_by, first + half_texel, first + 1.0 - half_texel);
}

fn ground_slope(uv: vec2<f32>, by: vec2<f32>, world: vec2<f32>, step: vec2<f32>) -> f32 {
    let size = max(material.params.x, 0.05);
    let ahead = ground_uv(uv, by);
    let back = ground_uv(uv, -by);
    // How much of the way was left at the side of the image.
    let whole = max(length(by) * 2.0, 1e-9);
    let part = select(1.0, max(distance(ahead, back) / whole, 0.25), ground_has_image());
    return (ground_kind(ahead, (world + step) / size) - ground_kind(back, (world - step) / size))
        / (2.0 * length(step) * part);
}

// Whether the material itself says where the path is.
fn has_path() -> bool {
    return ground_path() > 0.5 && !ground_has_image();
}

// How far a place on the square is from the border of the path that the
// material leads through it, in parts of the square. More than zero is turf.
fn path_border(uv: vec2<f32>) -> f32 {
    let at = uv - 0.5;
    var far = abs(at.y);
    if ground_path() > 2.5 {
        far = min(abs(at.x), abs(at.y));
    } else if ground_path() > 1.5 {
        far = abs(distance(at, vec2<f32>(-0.5, 0.5)) - 0.5);
    }
    return far - material.emissive.y * 0.5;
}

struct GroundEdge {
    // The direction from the path into the turf, and how far this place is
    // on that side of the border, in meters.
    out: vec2<f32>,
    far: f32,
    // An image has no direction far from the border, so what is painted there
    // fades out before. From 0 to 1.
    sure: f32,
};

fn ground_edge(uv: vec2<f32>, world: vec2<f32>, uv_x: vec2<f32>, uv_z: vec2<f32>, reach: f32) -> GroundEdge {
    var edge: GroundEdge;
    edge.sure = 1.0;
    if has_path() {
        let small = 0.01;
        let slope = vec2<f32>(
            path_border(uv + uv_x * small) - path_border(uv - uv_x * small),
            path_border(uv + uv_z * small) - path_border(uv - uv_z * small)) / (2.0 * small);
        edge.out = slope / max(length(slope), 0.00001);
        edge.far = path_border(uv) * meters_per_square(uv_x, uv_z);
        return edge;
    }
    let size = max(material.params.x, 0.05);
    let slope = vec2<f32>(
        ground_slope(uv, uv_x * reach, world, vec2<f32>(reach, 0.0)),
        ground_slope(uv, uv_z * reach, world, vec2<f32>(0.0, reach)));
    let steep = length(slope);
    edge.out = slope / max(steep, 0.00001);
    if !ground_has_image() {
        edge.far = clamp(ground_kind(uv, world / size) / max(steep, 0.00001), -100.0, 100.0);
        return edge;
    }
    // Images are too coarse for that, so look for the border on both sides.
    let here = ground_kind(uv, world / size);
    let to_turf = uv_x * edge.out.x + uv_z * edge.out.y;
    let way = select(1.0, -1.0, here > 0.0);
    edge.far = -way * 100.0;
    edge.sure = smoothstep(0.004, 0.04, steep * reach);
    if steep < 0.00001 {
        return edge;
    }
    let step = reach * 0.6;
    var before = here;
    for (var i = 1; i <= 5; i++) {
        let far = f32(i) * step;
        let there = ground_kind(ground_uv(uv, to_turf * far * way), world / size);
        if (there > 0.0) != (here > 0.0) {
            edge.far = -way * (far - step + step * before / (before - there));
            break;
        }
        before = there;
    }
    return edge;
}

fn meters_per_square(uv_x: vec2<f32>, uv_z: vec2<f32>) -> f32 {
    return 1.0 / max(length(vec2<f32>(uv_x.x, uv_z.x)), 0.00001);
}

// From the camera to a place.
fn view_direction(world: vec3<f32>) -> vec3<f32> {
    return normalize(world - globals.camera.xyz);
}

// What stays the same for all places that one pixel looks at.
struct GroundView {
    // On a plane: the ground seen from above, or a slope seen from a side.
    world: vec2<f32>,
    // Seen from above, which decides where turf and roads are.
    top: vec2<f32>,
    spot: vec2<f32>,
    uv: vec2<f32>,
    // How the image moves for each meter along X and Z, and for each pixel.
    uv_x: vec2<f32>,
    uv_z: vec2<f32>,
    pixel_x: vec2<f32>,
    pixel_y: vec2<f32>,
    // How much ground a pixel covers.
    footprint: f32,
    // The nearest border from `world`. The view only gets a few centimeters
    // away from there, so nothing has to look for it again.
    border: GroundEdge,
};

// The border from another place close by.
fn border_from(g: GroundView, at: vec2<f32>) -> GroundEdge {
    var border = g.border;
    border.far += dot(at - g.world, border.out);
    return border;
}

struct GroundLook {
    color: vec3<f32>,
    height: f32,
    gloss: f32,
    // How much of it is turf, and how high its blades are here.
    turf: f32,
    tuft: f32,
};

// Blades that hang over a border, from 0 to 1. The direction of a border is a
// little different at every pixel, and far from the middle of the world that
// would shake them to pieces. So they only lie in four directions, and blend
// from one to the next. Y is only the broad tufts: the height is made of them,
// because the view would miss single blades, which looks like dots.
fn edge_blade(at: vec2<f32>, out: vec2<f32>, far: f32) -> vec2<f32> {
    let sway = noise(at * 2.0) * 0.1;
    var sum = vec3<f32>(0.0, 0.0, 0.0001);
    for (var i = 0; i < 4; i++) {
        let slanted = select(0.0, select(0.70710678, -0.70710678, i == 3), i > 1);
        let way = vec2<f32>(select(select(1.0, 0.0, i == 1), 0.70710678, i > 1), select(slanted, 1.0, i == 1));
        let share = smoothstep(0.84, 0.98, abs(dot(out, way)));
        if share > 0.0 {
            let t = dot(at, vec2<f32>(-way.y, way.x)) + sway;
            let fine = noise(vec2<f32>(t * 38.0, far * 5.0));
            let broad = noise(vec2<f32>(t * 13.0 + 9.0, far * 3.0));
            sum += vec3<f32>(fine * 0.6 + broad * 0.4, broad, 1.0) * share;
        }
    }
    return sum.xy / sum.z;
}

// How high that grass is: as high as the turf it comes from, and on the path it
// lies on whatever is there.
fn grass_lies(road: f32, tuft: f32, far: f32) -> f32 {
    return max(0.2 + tuft * TURF_HIGH, (road + 0.05 + tuft * 0.3) * (1.0 - smoothstep(0.0, 0.15, far)));
}

// How far the edge of a path reaches, where 1 is half its width, and how high
// turf stands.
const BAND_END: f32 = 2.4;
const TURF_HIGH: f32 = 0.9;

// Short blades that lie over each other, which one only sees close up: X is how
// bright this place is, Y how high it lies, and Z whether there is a blade.
fn turf_blades(at: vec2<f32>) -> vec3<f32> {
    var found = vec3<f32>(0.0);
    for (var layer = 0; layer < 2; layer++) {
        let q = at * 17.0 + f32(layer) * 7.37;
        let cell = floor(q);
        for (var i = 0; i < 9; i++) {
            let c = cell + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
            let number = hash2(c + f32(layer) * 31.7);
            // Neighbors lean the same way, more or less.
            let angle = noise(c * 0.09) * 9.0 + number * 2.2;
            let way = vec2<f32>(cos(angle), sin(angle));
            let offset = q - c - cell_point(c + 3.3);
            let along = dot(offset, way) / 1.05 + 0.5;
            if along <= 0.0 || along >= 1.0 {
                continue;
            }
            let bow = (along - 0.5) * (along - 0.5) * (number - 0.5) * 0.9;
            let aside = dot(offset, vec2<f32>(-way.y, way.x)) + bow;
            let wide = 0.17 * sqrt(along) * (1.0 - along) * 2.2 + 0.004;
            let across = abs(aside) / wide;
            // The tips lie on top of the roots of others.
            let high = along * 0.55 + fract(number * 13.7) * 0.35 + f32(layer) * 0.1;
            if across < 1.0 && high > found.y {
                let fold = mix(0.86, 1.12, step(0.0, aside)) - across * across * 0.22;
                found = vec3<f32>(fold * mix(0.55, 1.18, along) * mix(0.85, 1.15, fract(number * 5.1)), high, 1.0);
            }
        }
    }
    return found;
}

fn ground_look(g: GroundView, at: vec2<f32>) -> GroundLook {
    let p = at / max(material.params.x, 0.05);
    let aside = g.uv_x * (at.x - g.world.x) + g.uv_z * (at.y - g.world.y);
    let spot = g.spot + aside;
    let uv = g.uv + aside;
    let has_image = ground_has_image();
    let top = at - g.world + g.top;
    let broad = fbm(top / max(material.params.x, 0.05) * 0.33 + 3.0);

    // Where plants grow: taken from the color image, or spread in patches.
    var sampled = vec4<f32>(1.0);
    if has_image {
        sampled = textureSampleGrad(color_texture, color_sampler, uv, g.pixel_x, g.pixel_y);
    }
    let image_alpha = sampled.a;
    let seen = sampled.rgb * material.color.rgb;
    let turf = turf_at(seen, broad, spot, top, meters_per_square(g.uv_x, g.uv_z));
    let turf_color = select(material.color.rgb, seen, has_image);
    let earth_color = select(material.color2.rgb, seen, has_image);

    // Its ends run out in patches, like anything laid on earth.
    let laid = select(1.0, smoothstep(0.0, 1.0, (image_alpha - 0.5) * 3.0 + fbm(top / max(material.params.x, 0.05) * 2.0)), has_image);
    let kind = ground_border();
    let width = max(material.extra.z, 0.02);
    let border = border_from(g, at);
    // From -1 at the path to 1 at the turf.
    let across = border.far * 2.0 / width;
    let in_band = ground_border() > 0.5 && abs(across) < BAND_END;
    // Only what shows is worth working out.
    let needs_turf = turf > 0.0 || (in_band && border.far > -0.3);
    let needs_earth = turf < 1.0 || in_band;
    let is_road = ground_road() > 0.5 && laid > 0.0;

    // Turf: short strokes in two directions that read as blades lying over
    // each other, with lighter and darker clumps.
    let q = p * 3.0;
    var tuft_height = 0.0;
    var grown = turf_color;
    if needs_turf {
        let stroke_a = noise(vec2<f32>(dot(q, vec2<f32>(0.8, 0.6)) * 2.2, dot(q, vec2<f32>(-0.6, 0.8)) * 9.0));
        let stroke_b = noise(vec2<f32>(dot(q, vec2<f32>(-0.5, 0.87)) * 2.2, dot(q, vec2<f32>(-0.87, -0.5)) * 11.0) + 13.0);
        tuft_height = clamp(stroke_a * 0.5 + stroke_b * 0.4 + noise(p * 33.0) * 0.25 - 0.08, 0.0, 1.0);
        grown = turf_color * mix(0.66, 1.2, tuft_height) * mix(0.84, 1.14, fbm(p * 2.3 + 5.0));
        grown = mix(grown, grown * vec3<f32>(1.25, 1.08, 0.55), smoothstep(0.55, 0.8, broad) * 0.5);
        // Single blades, until they get smaller than a few pixels.
        let close = 1.0 - smoothstep(0.0025, 0.007, g.footprint);
        if close > 0.0 {
            let blade = turf_blades(at);
            grown *= mix(1.0, mix(0.74, blade.x * 1.12, blade.z), close * 0.85);
            tuft_height = clamp(tuft_height + (blade.y - 0.5) * 0.22 * close * turf, 0.0, 1.0);
        }
    }

    // Earth: darker damp places, fine grains, thin cracks and round pebbles.
    var grain = 0.5;
    var bare = earth_color;
    var road_height = 0.0;
    var road_gloss = 0.0;
    if needs_earth {
        grain = noise(p * 46.0) * 0.6 + noise(p * 19.0) * 0.4;
    }
    if needs_earth && !(is_road && laid >= 1.0) {
        let crack_far = cracks(p * 1.3 + fbm(p * 2.6) * 0.5);
        let crack_here = smoothstep(0.35, 0.6, fbm(p * 0.7 + 9.0));
        let stone = nearest_pebble(p * PEBBLE_CELLS);
        // Neither goes on under a road.
        let is_open = 1.0 - select(0.0, smoothstep(0.1, 0.45, laid), is_road);
        let is_stone = step(0.0001, stone.y) * is_open;
        let size = mix(0.12, 0.30, fract(stone.y * 7.31));
        let crack_open = crack_here * is_open;
        let crack = thin_line(crack_far, 0.05, 1.3 / max(material.params.x, 0.05)) * crack_open;
        let pebble = is_stone * (1.0 - smoothstep(size * 0.82, size, stone.x));
        let dome = sqrt(max(1.0 - (stone.x / size) * (stone.x / size), 0.0));
        bare = earth_color * mix(0.74, 1.12, grain) * mix(0.78, 1.0, smoothstep(0.3, 0.7, broad));
        bare *= 1.0 - crack * 0.5;
        let stone_color = mix(earth_color * 1.2, vec3<f32>(0.06, 0.055, 0.05), 0.6)
            * mix(0.7, 1.25, fract(stone.y * 3.77));
        // Round: bright on top and dark where it sinks into the earth.
        bare = mix(bare * mix(1.0, 0.7, is_stone * (1.0 - smoothstep(size, size * 1.35, stone.x))),
            stone_color * mix(0.45, 1.25, dome), pebble);
        // The same shape as in `near_height`.
        road_height = max(0.3 - (1.0 - smoothstep(0.0, 0.11, crack_far)) * crack_open * 0.5 + pebble * dome * 0.65, 0.0)
            + grain * 0.12;
    }

    // What the road is made of, laid over the earth.
    if is_road && needs_earth {
        let road = road_look(ground_road(), at);
        bare = mix(bare, road.color, laid);
        road_height = mix(road_height, road.height, smoothstep(0.5, 1.0, laid));
        road_gloss = road.gloss * laid;
    }

    // The edge between the two is frayed, like turf that thins out.
    let edge = clamp(turf + (tuft_height - 0.5) * 0.5 * turf * (1.0 - turf) * 4.0, 0.0, 1.0);
    var base = mix(bare, grown, edge);
    var height = mix(road_height, tuft_height * TURF_HIGH, edge);

    // The edge of the path, painted over the place where the two meet.
    var painted = 0.0;
    var gloss = road_gloss * (1.0 - edge);
    // How much ground a pixel covers, which is as sharp as a line can be.
    let footprint = g.footprint;
    if in_band {
        let soft = max(footprint, 0.012);
        let wobble = (noise(at * 3.1) - 0.5) * width * 0.4;
        {
            // Without a blur between them.
            let blades = (tuft_height - 0.4) * 0.09 + wobble * 0.3;
            let turf_far = border.far + blades;
            let cut = smoothstep(-soft, soft, turf_far);
            // The picture is a mix of both colors here, so look further away
            // for how each of them is alone.
            let to_turf = g.uv_x * border.out.x + g.uv_z * border.out.y;
            let clean = max(0.45, width * 0.75);
            var green = turf_color;
            var brown = bare;
            if has_image {
                green = textureSampleLevel(color_texture, color_sampler,
                    ground_uv(uv, to_turf * (clean - border.far)), 0.0).rgb * material.color.rgb;
                let far_earth = textureSampleLevel(color_texture, color_sampler,
                    ground_uv(uv, to_turf * (-clean - border.far)), 0.0).rgb * material.color.rgb;
                brown = bare * mix(far_earth / max(earth_color, vec3<f32>(0.001)), vec3<f32>(1.0),
                    select(0.0, laid, ground_road() > 0.5));
            }
            let shaded = 1.0 - 0.55 * smoothstep(-0.09, 0.0, turf_far) * (1.0 - cut);
            var under = mix(brown * shaded, grown * green / max(turf_color, vec3<f32>(0.001)), cut);
            var under_height = mix(road_height, 0.2 + tuft_height * TURF_HIGH, cut);
            var top = vec3<f32>(0.0);
            var top_height = 0.0;
            var cover = 0.0;
            // How much of the edge counts for the height, if not the same.
            var raised = -1.0;
            if kind < EDGE_COBBLES + 0.5 {
                let cobbles = kind > EDGE_COBBLES - 0.5;
                let rows = select(1.0, 2.0, cobbles);
                let place = (across * 0.5 + 0.5) * rows;
                let row = clamp(floor(place), 0.0, rows - 1.0);
                let spacing = select(width * 1.05, width * 0.8, cobbles);
                let around_here = row_around(at, border, row, spacing);
                let found = stone_near(around_here.places, around_here.numbers, 0.0);
                // Field stones differ in size and do not lie in one line.
                let loose = select(1.0, 0.0, cobbles);
                let sway = (fract(found.y * 7.7) - 0.5) * 0.35 * loose;
                let thick = mix(1.0, mix(0.65, 1.0, fract(found.y * 5.3)), loose);
                let v = abs((place - row) * 2.0 - 1.0 + sway) / thick;
                let u = found.x;
                let power = mix(7.0, 2.4, loose);
                let round = pow(pow(u, power) + pow(v, power), 1.0 / power);
                let gap = select(0.88, 0.92, cobbles);
                let rim = soft / (width * 0.5 / rows);
                let inside = step(0.0, place) * step(place, rows);
                cover = (1.0 - smoothstep(gap - rim, gap + rim, round)) * inside;
                // Dark and damp where the stones sink in.
                let around = (1.0 - smoothstep(gap, gap + 0.45, round))
                    * smoothstep(-0.3, 0.0, place) * (1.0 - smoothstep(rows, rows + 0.3, place));
                under *= 1.0 - 0.5 * around;
                let bulge = sqrt(max(1.0 - round * round * 0.95, 0.0));
                let speck = noise(at * 60.0) * 0.6 + noise(at * 23.0) * 0.4;
                let gray = mix(0.13, 0.32, found.y);
                top = vec3<f32>(gray * mix(1.0, 1.1, fract(found.y * 3.1)), gray, gray * mix(0.86, 1.02, fract(found.y * 9.7)))
                    * mix(0.8, 1.15, speck) * mix(0.55, 1.12, bulge);
                top_height = 0.5 + bulge * 1.5 + speck * 0.12;
            } else if kind < EDGE_GRASS + 0.5 {
                // Long blades hang over the border.
                let blades = edge_blade(at, border.out, border.far);
                let blade = blades.x;
                let tip = width * (blade * 1.5 - 0.95);
                cover = smoothstep(-soft, soft, border.far + tip) * (1.0 - smoothstep(width * 0.5, width * 1.2, border.far));
                under *= 1.0 - 0.5 * smoothstep(-0.14, 0.0, border.far + tip) * (1.0 - smoothstep(0.0, width, border.far));
                top = green * mix(0.6, 1.5, blade) * mix(0.85, 1.15, noise(at * 31.0));
                // The same shape as in `near_height`.
                raised = smoothstep(-0.04, 0.12, border.far + width * (blades.y * 1.3 - 0.85)) * (1.0 - smoothstep(width * 0.5, width * 1.2, border.far));
                top_height = grass_lies(road_height, tuft_height, border.far);
                // Further out it is the turf that grows there.
                top = mix(top, grown * green / max(turf_color, vec3<f32>(0.001)), smoothstep(0.0, width * 0.7, border.far));
            } else {
                // Loose earth, snow or ice that lies over the border. Blades
                // stick out of it, and it runs out in patches on the road.
                let patches = fbm(at * 2.6 + 4.0) * 0.55 + noise(at * 11.0) * 0.25 + noise(at * 37.0) * 0.2;
                let inside = 1.0 - abs(border.far + wobble) * 2.0 / width;
                let through = select(patches, tuft_height * 0.75 + patches * 0.25, border.far > 0.0);
                let grip = max(0.1, soft * 3.0 / width);
                cover = smoothstep(-grip, grip, inside + (patches - 0.5) * 1.1 - (through - 0.45) * 0.9);
                // Lumps of earth, or the cracks of ice.
                let is_dirt = kind < EDGE_DIRT + 0.5;
                let crumb = nearest_two(select(ice_place(at), at * 11.0, is_dirt));
                var look: RoadLook;
                if kind < EDGE_SNOW + 0.5 {
                    look = snow_look(at, noise(at * 55.0) * 0.55 + noise(at * 21.0) * 0.45);
                } else {
                    look = ice_look(at, crumb.y - crumb.x, fbm(at * 0.8 + 11.0));
                }
                top = look.color;
                top_height = look.height + 0.25 * cover;
                gloss = look.gloss;
                if is_dirt {
                    let round = 1.0 - smoothstep(0.10, 0.34 * crumb.z + 0.1, crumb.x);
                    top = material.color2.rgb * mix(0.62, 1.05, grain) * mix(1.0, 1.35, round * crumb.z);
                    top_height = 0.25 * cover + grain * 0.2 + round * 0.4;
                }
            }
            painted = laid * border.sure * (1.0 - smoothstep(BAND_END - 0.4, BAND_END, abs(across)));
            base = mix(base, mix(under, top, cover), painted);
            height = mix(height, mix(under_height, top_height, select(cover, raised, raised >= 0.0)), painted);
            gloss = mix(road_gloss * (1.0 - edge), mix(road_gloss * (1.0 - cut), gloss, cover), painted);
        }
    }

    var look: GroundLook;
    look.color = base;
    look.height = height;
    look.gloss = gloss;
    look.turf = edge;
    look.tuft = tuft_height;
    return look;
}

fn turf_at(seen: vec3<f32>, broad: f32, spot: vec2<f32>, at: vec2<f32>, meters: f32) -> f32 {
    if ground_has_image() {
        return smoothstep(0.52, 0.66, seen.g / max(seen.r, 0.001))
            * smoothstep(1.0, 1.5, seen.g / max(seen.b, 0.001));
    }
    if has_path() {
        let far = path_border(spot) * meters;
        return smoothstep(-0.12, 0.12, far + (noise(at * 3.0) - 0.5) * 0.16);
    }
    return 1.0 - smoothstep(0.0, 0.16, (broad - 0.5) * 2.0 + material.params.w * 2.0 - 1.0);
}

// The highest that anything around a place gets, so that no step is wasted.
fn relief_top(g: GroundView, look: GroundLook) -> f32 {
    var top = select(0.0, TURF_HIGH, look.turf > 0.0);
    if look.turf < 1.0 {
        let kind = ground_road();
        var road = 0.95;
        if kind > ROAD_SNOW + 0.5 { road = 0.35; }
        else if kind > ROAD_SAND + 0.5 { road = 1.4; }
        else if kind > ROAD_GRAVEL + 0.5 { road = 0.5; }
        else if kind > ROAD_COBBLES + 0.5 { road = 0.95; }
        else if kind > ROAD_ASPHALT + 0.5 { road = 1.5; }
        else if kind > ROAD_CONCRETE + 0.5 { road = 0.3; }
        else if kind > ROAD_EARTH + 0.5 { road = 0.15; }
        top = max(top, road);
    }
    let kind = ground_border();
    if kind > 0.5 {
        let width = max(material.extra.z, 0.02);
        if abs(g.border.far) < width * 0.5 * BAND_END + 0.15 {
            var edge = 2.15;
            if kind > EDGE_SNOW + 0.5 { edge = 0.7; }
            else if kind > EDGE_DIRT + 0.5 { edge = 1.8; }
            else if kind > EDGE_GRASS + 0.5 { edge = 0.95; }
            else if kind > EDGE_COBBLES + 0.5 { edge = 1.4; }
            top = max(top, edge);
        }
    }
    return top;
}
