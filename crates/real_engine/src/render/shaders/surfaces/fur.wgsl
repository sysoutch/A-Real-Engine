// Fur: thin layers over a surface, each a little further out. Every layer shows where the
// hairs go through it, so together they look like hairs that stand out. See `fur.rs`.

struct FurVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    // Where the hair grows out of the thing at rest, in meters, and how that place faces.
    // Hairs stay where they are on the skin, whatever bones do.
    @location(4) root: vec3<f32>,
    @location(5) rest: vec3<f32>,
    // Which way the hairs go here, and how far out the layer is, from 0 to 1.
    @location(6) way: vec4<f32>,
};

// Turns the cells that hairs grow in, so that they line up with no side of a thing.
const FUR_TURN: mat3x3<f32> = mat3x3<f32>(
    vec3<f32>(0.6124, 0.5000, 0.6124), vec3<f32>(-0.7392, 0.6294, 0.2253), vec3<f32>(-0.2728, -0.5916, 0.7578));

fn fur_varyings(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> FurVaryings {
    var out: FurVaryings;
    let high = i.region.y;
    let scale = max(length(m[0].xyz), max(length(m[1].xyz), length(m[2].xyz)));
    let long = material.fur.x * scale;
    let place = (m * vec4<f32>(v.position, 1.0)).xyz;
    let rest = unfold(v.normal);
    let n = world_normal(m, rest);
    // Combed along the surface. What points into it or out of it changes nothing.
    let lay = (m * vec4<f32>(material.fur_lay.xyz, 0.0)).xyz / max(scale, 1e-6);
    var flat_way = lay - n * dot(lay, n);
    flat_way *= min(1.0, 0.95 / max(length(flat_way), 1e-4));
    if material.fur_lay.w > 0.0 {
        let t = globals.camera.w;
        let gust = sin(t * 1.3 + dot(place, vec3<f32>(1.1, 0.7, 1.7))) * 0.6
            + sin(t * 3.1 + dot(place, vec3<f32>(4.1, 3.3, 5.2))) * 0.4;
        let blown = vec3<f32>(0.8, 0.1, 0.5) * gust * material.fur_lay.w;
        flat_way += (blown - n * dot(blown, n)) * 0.7;
    }
    let down = min(length(flat_way), 1.0);
    let world = place + long * high
        * (n * (1.0 - 0.5 * down * high) + flat_way * (0.35 + 0.65 * high));
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = n;
    out.uv = shown_uv(v.uv);
    out.color = i.color * v.color;
    out.root = FUR_TURN * v.position * scale;
    out.rest = FUR_TURN * rest;
    out.way = vec4<f32>(normalize(n * (1.0 - down * high) + flat_way * (0.35 + 1.3 * high)), high);
    return out;
}

@vertex
fn vs_fur(v: VertexIn, i: InstanceIn) -> FurVaryings {
    return fur_varyings(v, i, model_matrix(i));
}

@vertex
fn vs_fur_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> FurVaryings {
    return fur_varyings(v, i, skin_matrix(i, b));
}

// Four random numbers for a cell of space, from 0 to 1.
fn fur_random(cell: vec3<f32>) -> vec4<f32> {
    let c = vec3<u32>(vec3<i32>(cell));
    var h = c.x * 1664525u + c.y * 22695477u + c.z * 134775813u + 1013904223u;
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    let more = h * 747796405u + 2891336453u;
    return vec4<f32>(vec4<u32>(h & 1023u, (h >> 10u) & 1023u, (h >> 20u) & 1023u, more >> 22u)) / 1023.0;
}

// How dark hairs are down where others stand around them.
fn fur_depth(high: f32) -> f32 {
    return mix(1.0 - material.fur_look.x, 1.0, smoothstep(0.0, 0.85, high));
}

// What the surface below hairs is darkened with. From afar nobody sees between them, and it
// takes on how light they are all together.
fn below_fur(uv: vec2<f32>, world: vec3<f32>) -> f32 {
    if material.fur.x <= 0.0 || low_poly() {
        return 1.0;
    }
    let pixel = min(length(dpdx(world)), length(dpdy(world)));
    let near = smoothstep(1.0, 5.0, material.fur.x / max(pixel, 1e-6));
    let long = fur_long(uv);
    return mix(1.0, mix(fur_depth(0.55), fur_depth(0.12), near), smoothstep(0.0, 0.25, long));
}

// How long hairs are at a place, as a share of the longest.
fn fur_long(uv: vec2<f32>) -> f32 {
    return select(1.0, textureSampleLevel(height_texture, color_sampler, uv, 0.0).r, material.fur_tips.w > 0.5);
}

// Light on hairs: soft around their sides, with a shine across them.
fn fur_light(base: vec3<f32>, world: vec3<f32>, n: vec3<f32>, way: vec3<f32>, shine: f32, openness: f32) -> vec3<f32> {
    let v = normalize(globals.camera.xyz - world);
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    let sun = globals.sun_direction.xyz;
    let facing = max((dot(n, sun) + 0.3) / 1.3, 0.0);
    var color = vec3<f32>(0.0);
    if facing > 0.0 {
        let along = dot(way, normalize(sun + v));
        let gloss = pow(max(1.0 - along * along, 0.0), 40.0) * shine;
        color = globals.sun_color.rgb * shadow_on(world, n) * facing
            * (base * (0.318 + 0.15 * rim) + mix(vec3<f32>(0.1), base, 0.6) * gloss * 0.35);
    }
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let far = max(dot(offset, offset), 0.01);
        let ratio = far / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        let toward = normalize(offset);
        let along = dot(way, normalize(toward + v));
        let gloss = pow(max(1.0 - along * along, 0.0), 40.0) * shine;
        color += light.color.rgb * window * window * lamp_cone(light, offset) / far
            * max((dot(n, toward) + 0.3) / 1.3, 0.0)
            * (base * 0.318 + mix(vec3<f32>(0.1), base, 0.6) * gloss * 0.35);
    }
    color *= mix(1.0, openness, DIRECT_SHADE);
    return color + light_around(world, n) * base * (1.0 + 0.5 * rim) * openness * sky_share;
}

// The hair that is nearest to a place.
struct Hair {
    // How far away its middle is, counted in cells, and how long it is as a share.
    away: f32,
    share: f32,
    random: vec4<f32>,
    // The same for all hairs of a tuft.
    tuft: vec4<f32>,
};

// Hairs that stand on the surface.
fn standing_hair(root: vec3<f32>, rest: vec3<f32>, dense: f32, fewer: f32, high: f32) -> Hair {
    var hair: Hair;
    hair.share = 1.0;
    var place = root * dense;
    // Hairs lean towards the middle of their tuft, the more the further out.
    let wide = place / 9.0 + 0.35 * sin(place.yzx * 0.31 + 1.7);
    let tuft_cell = floor(wide);
    let tuft = fur_random(tuft_cell + 31.0);
    hair.tuft = tuft;
    let tufts = material.fur_look.y;
    var lean = (tuft_cell + 0.25 + tuft.xyz * 0.5 - wide) * 9.0 * tufts * high * 0.6;
    place -= lean - rest * dot(lean, rest);
    if material.fur.w > 0.0 {
        let side = normalize(cross(rest, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(rest.y) > 0.8)));
        let turn = high * 7.0 + tuft.w * 6.28318;
        let round = side * (cos(turn) - cos(tuft.w * 6.28318)) + cross(rest, side) * (sin(turn) - sin(tuft.w * 6.28318));
        place += round * material.fur.w * 1.6 / fewer;
    }
    // One hair in every cell of space that the surface goes through: this needs no places
    // on an image, and has no seams.
    let cell = floor(place);
    hair.random = fur_random(cell);
    let out = place - (cell + 0.18 + hair.random.xyz * 0.64);
    hair.away = length(out - rest * dot(out, rest));
    return hair;
}

// Hairs that lie along the surface and follow the image downwards, as on heads. `uv` is in
// meters. Each one comes out from below others, and goes back down at its end.
fn lying_hair(uv: vec2<f32>, dense: f32, high: f32) -> Hair {
    var hair: Hair;
    let long = material.bumps.w;
    // They are never quite beside each other.
    let wave = sin(uv.y / long * 2.3 + uv.x * 90.0) * 0.0011 + sin(uv.y / long * 5.1 + uv.x * 210.0) * 0.0005;
    var across = (uv.x + wave) * dense;
    let wide = across / 7.0;
    let bundle = floor(wide);
    hair.tuft = fur_random(vec3<f32>(bundle, 17.0, 5.0));
    across -= (bundle + 0.3 + hair.tuft.x * 0.4 - wide) * 7.0 * material.fur_look.y * high * 0.5;
    let column = floor(across);
    let start = fur_random(vec3<f32>(column, 3.0, 11.0));
    let along = uv.y / long + start.x * 7.0;
    hair.random = fur_random(vec3<f32>(column, floor(along), 23.0));
    hair.away = abs(across - column - 0.32 - hair.random.x * 0.36);
    let part = fract(along);
    hair.share = pow(max(4.0 * part * (1.0 - part), 0.0), 0.2);
    return hair;
}

@fragment
fn fs_fur(in: FurVaryings) -> @location(0) vec4<f32> {
    let high = in.way.w;
    let image = textureSample(color_texture, color_sampler, in.uv);
    // How much of the skin a pixel covers, before anything jumps. Seen from the side that is
    // a lot one way and little the other.
    let across = dpdx(in.root);
    let along = dpdy(in.root);
    let pixel = sqrt(max(length(cross(across, along)), 1e-14));
    let long = fur_long(in.uv);
    if long <= 0.02 || low_poly() {
        discard;
    }
    let lies = material.bumps.w > 0.0;
    let side_x = vec2<f32>(dpdx(in.uv.x), dpdy(in.uv.x));
    let strand = way_of_strands(in.world, in.uv);
    let size = select(pixel, length(side_x), lies);
    // Hairs thinner than a pixel would glitter. From afar, fewer and thicker ones stand
    // for them.
    let fewer = exp2(max(ceil(log2(max(size * material.fur.y * select(2.6, 1.5, lies), 1e-6))), 0.0));
    let dense = material.fur.y / fewer;
    let rest = normalize(in.rest);
    let tufts = material.fur_look.y;
    var hair: Hair;
    if lies {
        hair = lying_hair(in.uv, dense, high);
    } else {
        hair = standing_hair(in.root, rest, dense, fewer, high);
    }
    let random = hair.random;
    let tuft = hair.tuft;
    let away = hair.away;
    let own_long = long * hair.share * mix(0.45, 1.0, random.w) * (1.0 - 0.45 * tufts * tuft.w);
    let part = high / max(own_long, 0.001);
    let thick = 0.62 * material.fur.z * pow(max(1.0 - part, 0.0), 0.6);
    let edge = max(size * dense, 0.02);
    let cover = clamp((thick - away) / edge + 0.5, 0.0, 1.0);
    // Where nothing smooths the edges, this alone decides.
    if part >= 1.0 || thick <= 0.0 || cover < 0.35 {
        discard;
    }
    var base = image.rgb * material.color.rgb * in.color.rgb;
    base *= mix(vec3<f32>(1.0), material.fur_tips.rgb, smoothstep(0.35, 1.0, part) * material.fur_look.w);
    // From afar, single hairs melt into the color they have together.
    let far = smoothstep(select(0.25, 0.9, lies), select(1.6, 6.0, lies), size * material.fur.y);
    let depth = mix(fur_depth(high / max(long, 0.05)), fur_depth(0.55), far * 0.75);
    base *= depth * mix(0.80 + 0.40 * random.x, 1.0, far * 0.8) * (1.0 + (tuft.y - 0.5) * 0.35 * tufts);
    let n = normalize(in.normal);
    let usual = select(in.way.xyz, strand, lies);
    let way = normalize(usual + (random.yzx - 0.5) * select(0.25, 0.20 * (1.0 - smoothstep(0.1, 0.6, size * material.fur.y)), lies));
    // How open the place is, is only known for the surface below.
    let soft = normalize(n + (random.xyz - 0.5) * select(0.3, 0.1, lies) * (1.0 - far));
    let shine = select(material.fur_look.z * part, 0.0, lies);
    var color = fur_light(base, in.world, soft, way, shine, 1.0);
    if lies {
        strand_way = way;
        color += light_along_strands(in.world, n, base);
    }
    return vec4<f32>(finish(color, in.world), cover);
}
