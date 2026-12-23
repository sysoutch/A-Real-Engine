// ---------------------------------------------------------------- terrain

// Ground made of volume, see the crate `real_terrain`. This follows
// shader.wgsl and uses what is there. The corners of its meshes bring how much
// of the sky they see and how bare they are in `uv`, and what was painted there
// in `color`: grass, sand, rock and earth.
//
// Every kind of ground is a small image that repeats: which way its bumps face
// in red and green, how high they are in blue, how bright in alpha. It is laid
// on from three sides, so nothing is stretched on walls.

const TERRAIN_ROCK: i32 = 0;
const TERRAIN_SAND: i32 = 1;
const TERRAIN_TURF: i32 = 2;

struct TerrainMap {
    bump: vec3<f32>,
    height: f32,
    tone: f32,
};

// Where a pixel is, how that changes from pixel to pixel, and how much each of
// the three sides counts.
struct TerrainView {
    at: vec3<f32>,
    step_x: vec3<f32>,
    step_y: vec3<f32>,
    sides: vec3<f32>,
};

fn terrain_map(kind: i32, g: TerrainView, scale: f32) -> TerrainMap {
    var sum = TerrainMap(vec3<f32>(0.0), 0.0, 0.0);
    for (var side = 0; side < 3; side++) {
        let share = g.sides[side];
        if share <= 0.0 {
            continue;
        }
        // The other two directions.
        let u = select(0, 2, side == 0);
        let v = select(1, 2, side == 1);
        let uv = vec2<f32>(g.at[u], g.at[v]) * scale + f32(side) * 0.37;
        let dx = vec2<f32>(g.step_x[u], g.step_x[v]) * scale;
        let dy = vec2<f32>(g.step_y[u], g.step_y[v]) * scale;
        var seen: vec4<f32>;
        if kind == TERRAIN_ROCK {
            seen = textureSampleGrad(normal_texture, color_sampler, uv, dx, dy);
        } else if kind == TERRAIN_SAND {
            seen = textureSampleGrad(surface_texture, color_sampler, uv, dx, dy);
        } else {
            seen = textureSampleGrad(height_texture, color_sampler, uv, dx, dy);
        }
        let bump = seen.xy * 2.0 - 1.0;
        var turned = vec3<f32>(0.0);
        turned[u] = bump.x;
        turned[v] = bump.y;
        sum.bump += turned * share;
        sum.height += seen.z * share;
        sum.tone += (seen.w * 2.0 - 1.0) * share;
    }
    return sum;
}

// How much grass, sand, rock and earth is at a place. Blades of grass stand
// where `Material::terrain_green` finds the same.
fn terrain_kinds(world: vec3<f32>, up: f32, uv: vec2<f32>, painted: vec4<f32>, uneven: f32) -> vec4<f32> {
    let steep = material.params.w;
    let slope = up + uneven * 0.16;
    let wall = 1.0 - smoothstep(steep - 0.05, steep + 0.07, slope);
    // Between grass and rock there is a rim without either.
    let rim = 1.0 - smoothstep(steep + 0.05, steep + 0.19, slope);
    let low = 1.0 - smoothstep(-0.25, 0.25, world.y - material.params.z + uneven * 0.9);
    let hidden = 1.0 - smoothstep(0.3, 0.55, uv.x + uneven * 0.2);
    let dry = max(max(low, rim), hidden);
    let flat_part = 1.0 - wall;
    // Where somebody dug, earth shows between the sand.
    let dug = uv.y * (1.0 - low) * smoothstep(-0.25, 0.35, uneven + 0.1);
    let green = flat_part * (1.0 - dry) * (1.0 - uv.y);
    let own = vec4<f32>(
        green,
        (flat_part - green) * (1.0 - dug),
        wall,
        (flat_part - green) * dug,
    );
    let rest = max(1.0 - dot(painted, vec4<f32>(1.0)), 0.0);
    return own * rest + painted;
}

@fragment
fn fs_terrain(in: Varyings) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal);
    let geometric = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let world = in.world;
    let broad = fbm(world.xz * 0.11 + world.y * 0.07);
    let open = openness_at(in.clip.xy);
    // Never quite black, light always finds a way.
    sky_share = mix(0.045, 1.0, in.uv.x * in.uv.x * (3.0 - 2.0 * in.uv.x));
    let grass_color = material.color.rgb * mix(vec3<f32>(0.78, 0.9, 0.8), vec3<f32>(1.22, 1.08, 0.86), broad);
    let sand_color = material.emissive.rgb;
    let rock_color = material.color2.rgb;
    let earth_color = material.extra.rgb;

    if low_poly() {
        let kinds = terrain_kinds(world, geometric.y, in.uv, in.color, 0.0);
        let sum = max(dot(kinds, vec4<f32>(1.0)), 0.001);
        let base = (grass_color * kinds.x + sand_color * kinds.y + rock_color * kinds.z + earth_color * kinds.w) / sum;
        let color = shade(world, geometric, geometric, base, 0.0, 0.9, open);
        return vec4<f32>(finish(color, world), 1.0);
    }

    var g: TerrainView;
    let size = 0.3 / max(material.params.x, 0.05);
    g.at = world * size;
    g.step_x = dpdx(g.at);
    g.step_y = dpdy(g.at);
    // Most pixels face one way and only pay for a single side.
    var sides = pow(abs(geometric), vec3<f32>(5.0));
    sides = max(sides / (sides.x + sides.y + sides.z) - 0.05, vec3<f32>(0.0));
    g.sides = sides / (sides.x + sides.y + sides.z);

    let uneven = (fbm(world.xz * 0.55 + world.y * 0.31 + 4.0) - 0.5) * 1.6;
    let kinds = terrain_kinds(world, geometric.y, in.uv, in.color, uneven);

    // What lies higher at the border of two kinds covers the other.
    var heights = vec4<f32>(0.0);
    var grass: TerrainMap;
    var sand: TerrainMap;
    var rock: TerrainMap;
    var earth: TerrainMap;
    var chunks: TerrainMap;
    if kinds.x > 0.004 {
        grass = terrain_map(TERRAIN_TURF, g, 1.35);
        heights.x = grass.height;
    }
    if kinds.y > 0.004 {
        sand = terrain_map(TERRAIN_SAND, g, 0.8);
        heights.y = sand.height * 0.7;
    }
    if kinds.z > 0.004 {
        // Large broken faces, and the same again as fine grain.
        chunks = terrain_map(TERRAIN_ROCK, g, 0.31);
        rock = terrain_map(TERRAIN_ROCK, g, 1.27);
        heights.z = chunks.height * 0.65 + rock.height * 0.35;
    }
    if kinds.w > 0.004 {
        earth = terrain_map(TERRAIN_ROCK, g, 2.1);
        heights.w = earth.height * 0.8;
    }
    let ranked = select(vec4<f32>(-1.0), kinds + heights * 0.55, kinds > vec4<f32>(0.004));
    let top = max(max(ranked.x, ranked.y), max(ranked.z, ranked.w)) - 0.22;
    var shares = max(ranked - top, vec4<f32>(0.0));
    shares /= max(dot(shares, vec4<f32>(1.0)), 0.0001);

    var base = vec3<f32>(0.0);
    var bump = vec3<f32>(0.0);
    var cavity = 0.0;
    if shares.x > 0.0 {
        let clump = fbm(world.xz * 0.9 + 20.0);
        var color = grass_color * mix(0.55, 1.3, grass.tone) * mix(0.8, 1.18, clump);
        color = mix(color, color * vec3<f32>(1.3, 1.08, 0.6), smoothstep(0.55, 0.8, broad) * 0.5);
        base += color * shares.x;
        bump += grass.bump * 0.6 * shares.x;
        cavity += mix(0.62, 1.0, grass.height) * shares.x;
    }
    if shares.y > 0.0 {
        let color = sand_color * mix(0.8, 1.12, sand.tone) * mix(0.86, 1.08, broad);
        base += color * shares.y;
        bump += sand.bump * 0.5 * shares.y;
        cavity += mix(0.85, 1.0, sand.height) * shares.y;
    }
    if shares.z > 0.0 {
        // Layers that the rock grew in, a little bent.
        let height = world.y + (fbm(world.xz * 0.06) - 0.5) * 5.0;
        let layer = noise(vec2<f32>(height * 1.15, 3.7)) * 0.65 + noise(vec2<f32>(height * 3.4, 9.1)) * 0.35;
        let warm = mix(vec3<f32>(0.80, 0.84, 0.92), vec3<f32>(1.22, 1.06, 0.90), layer);
        var color = rock_color * mix(vec3<f32>(1.0), warm, min(material.extra.w, 1.5));
        // Dug free, with a little earth on it.
        color = mix(color, earth_color * 1.25, in.uv.y * smoothstep(-0.3, 0.6, uneven) * 0.4);
        color *= mix(0.72, 1.24, chunks.tone * 0.6 + rock.tone * 0.4) * mix(0.84, 1.12, broad);
        base += color * shares.z;
        bump += (chunks.bump * 1.05 + rock.bump * 0.55) * shares.z;
        cavity += mix(0.4, 1.0, smoothstep(0.05, 0.6, heights.z)) * shares.z;
    }
    if shares.w > 0.0 {
        let color = earth_color * mix(0.68, 1.25, earth.tone) * mix(0.85, 1.1, broad);
        base += color * shares.w;
        bump += earth.bump * 0.6 * shares.w;
        cavity += mix(0.5, 1.0, earth.height) * shares.w;
    }
    var roughness = 0.92;

    // Dark and smooth where water reaches it.
    let area = globals.water_area;
    if globals.water.w > 0.5 && world.x > area.x && world.z > area.y && world.x < area.z && world.z < area.w {
        let above = world.y - globals.water.x - uneven * 0.12;
        let wet = (1.0 - smoothstep(0.05, 0.42, above)) * (1.0 - shares.x);
        base *= mix(1.0, 0.58, wet);
        roughness = mix(roughness, 0.5, wet);
    }

    // Bumps may not turn a place away from where the surface faces.
    let flat_bump = bump - geometric * dot(bump, geometric);
    let n = normalize(geometric + flat_bump * material.params.y);
    let color = shade(world, n, geometric, base * mix(1.0, cavity, 0.6), 0.0, roughness, open * cavity);
    return vec4<f32>(finish(color, world), 1.0);
}

// For drivers that refuse the program above. One image from one side.
@fragment
fn fs_terrain_simple(in: Varyings) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let kinds = terrain_kinds(in.world, n.y, in.uv, in.color, 0.0);
    let base = material.color.rgb * kinds.x + material.emissive.rgb * kinds.y
        + material.color2.rgb * kinds.z + material.extra.rgb * kinds.w;
    let at = surface_uv(in.world, n) * (0.38 / max(material.params.x, 0.05));
    let tone = textureSample(normal_texture, color_sampler, at).a * 2.0 - 1.0;
    let lit = max(dot(n, globals.sun_direction.xyz), 0.0) * shadow(in.world, n);
    let color = base * mix(0.72, 1.24, tone) * mix(0.12, 1.0, max(in.uv.x, lit));
    var shown = simple_light(color, n, lit);
    // Caves are lit by lamps.
    for (var i = 0; i < i32(globals.counts.x); i++) {
        let light = globals.points[i];
        let offset = light.position_range.xyz - in.world;
        let far = max(dot(offset, offset), 0.01);
        let window = clamp(1.0 - far / (light.position_range.w * light.position_range.w), 0.0, 1.0);
        shown += base * light.color.rgb * window * window * max(dot(n, normalize(offset)), 0.0) * 0.318 / far;
    }
    return vec4<f32>(simple_fog(shown, in.world), 1.0);
}
