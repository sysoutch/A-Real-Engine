struct PointLight {
    position_range: vec4<f32>,
    color: vec4<f32>,         // color, where the cone of a spotlight begins to fade
    aim: vec4<f32>,           // where a spotlight shines, where its cone ends, as cosines
};

// Shines on sprites, see light_2d.rs.
struct FlatLight {
    place: vec4<f32>,         // position, range
    color: vec4<f32>,         // color, how many layers it reaches
    way: vec4<f32>,           // where a sun shines, height, it is a sun
    shade: vec4<f32>,         // how dark shadows are, softness, length, depth of light in things
};

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>, // into the shadow maps, in meters
    shadow_maps: array<vec4<f32>, 4>, // middle, one by the reach (0 for none), bias
    camera: vec4<f32>,        // position, time
    sun_direction: vec4<f32>, // towards the sun, shadows on
    sun_color: vec4<f32>,
    sky: vec4<f32>,           // color, target needs sRGB encoding
    horizon: vec4<f32>,       // color, fog density
    counts: vec4<f32>,        // lamps, ambient, presences, the camera may be under water
    shadows: vec4<f32>,       // size of a shadow pixel, softness, strength, scene color can be read
    occlusion: vec4<f32>,     // strength, radius, scene depth can be read, openness can be read
    relief: vec4<f32>,        // steps into height maps, steps to the sun, how far away, how deep
    seams: vec4<f32>,         // how far edges blend, directions, steps, pixels per meter at distance 1
    depth: vec4<f32>,         // turns a stored depth into a distance, see view_depth
    water: vec4<f32>,         // height of the surface, how far one sees, light pattern, there is water
    water_area: vec4<f32>,    // lowest x and z, highest x and z
    water_color: vec4<f32>,
    water_deep: vec4<f32>,
    water_waves: vec4<f32>,   // height, speed and size of the waves
    trails: vec4<f32>,        // middle x and z, width, there are trails
    look: vec4<f32>,          // exposure, contrast, saturation, temperature
    look_glow: vec4<f32>,     // bloom, bloom threshold, vignette, fade
    look_grain: vec4<f32>,    // grain, the look changes the picture, low-poly style, smooth stairs
    sky_clouds: vec4<f32>,    // how much is covered, softness, size, speed
    sky_light: vec4<f32>,     // clouds in the light, stars
    sky_shade: vec4<f32>,     // clouds in the shade, northern lights
    sky_glow: vec4<f32>,      // color around a low sun, strength
    sky_more: vec4<f32>,      // size of the sun, it is a moon, looks into clouds, brightness of the picture
    sky_image: vec4<f32>,     // how far the picture is turned, 0 to 1; draws into an image
    plants: vec4<f32>,        // how many meters away plants begin to thin out, zero if they never do
    detail: vec4<f32>,        // water and snow: 0 low, 1 medium, 2 high; share of the blades of grass, the picture keeps true light
    presences: array<vec4<f32>, 8>, // position, radius
    flat_light: vec4<f32>,    // light on sprites from everywhere, there is light for sprites
    flat_counts: vec4<f32>,   // lights for sprites, their first row in extra_map, own shaders can read scene_color
    flat_lights: array<FlatLight, 16>,
    around: array<vec4<f32>, 6>, // where each side of extra_map was seen from, it is there
    mirror: array<vec4<f32>, 3>, // the plane of the flat mirror; where its image is in extra_map; how far one may be from the plane, it is there
    light_above: vec4<f32>,   // light from everywhere on what faces up, light is shown as it is, without the curve of film
    light_below: vec4<f32>,   // and on what faces down, how many pixels high a letter is if the picture is made of them
    fog: vec4<f32>,           // how it grows: 0 usual, 1 squared, 2 between two distances; its numbers; the light above and below is not from the sky
};

struct Material {
    color: vec4<f32>,
    color2: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
    options: vec4<f32>,       // cutout limit, unlit, see-through, has a color image
    outline: vec4<f32>,       // color, width
    uv: vec4<f32>,            // how often images repeat, how far they are moved
    slant: vec4<f32>,         // turns images: across for down, down for across, planes that cut it, whether shadows never fall on it
    cuts: array<vec4<f32>, 4>, // what is below one of these is left out
};

// All lamps that shine into the picture, and which of them reach into each
// slice of the space around the camera, see lamps.rs.
struct Lamps {
    each: array<PointLight, 256>,
    slices: array<vec4<u32>, 240>, // two for each of 40 slices along x, y and z
};

@group(0) @binding(16) var<uniform> lamps: Lamps;
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var bone_texture: texture_2d<f32>; // three texels per bone
// Solid things, drawn before the picture. Read as plain numbers through a
// sampler that does not blend, which is the one way WebGL2 gives them out.
@group(0) @binding(4) var scene_depth: texture_2d<f32>;
@group(0) @binding(7) var depth_sampler: sampler;
@group(0) @binding(8) var occlusion_map: texture_2d<f32>; // how open each pixel is
// The picture of everything solid that does not mirror, finished and ready to
// show. Water and shiny surfaces are drawn after it and read it.
@group(0) @binding(9) var scene_color: texture_2d<f32>;
// Which thing every pixel of the scene depth belongs to, as two bytes, and how
// much it blends into others. All zero where nothing blends.
@group(0) @binding(10) var object_map: texture_2d<f32>;
@group(0) @binding(5) var trail_map: texture_2d<f32>;     // pressed snow in red, piled snow in green
@group(0) @binding(6) var trail_sampler: sampler;
@group(0) @binding(11) var noise_map: texture_2d<f32>;    // random numbers, 256 by 256
@group(0) @binding(12) var sky_map: texture_2d<f32>;      // a picture of the whole sky
@group(0) @binding(13) var sky_sampler: sampler;

// Where the rays of the lights for sprites enter the first thing and leave it,
// and the same for the next ray.
// Without such lights, what is around the camera instead: six sides in two rows,
// with the distance in alpha, see around.rs, and below them the image of a flat
// mirror, see mirror.rs. Browsers have no room for both.
@group(0) @binding(14) var extra_map: texture_2d<f32>;

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var color_texture: texture_2d<f32>;
@group(1) @binding(2) var color_sampler: sampler;
@group(1) @binding(3) var normal_texture: texture_2d<f32>;
@group(1) @binding(4) var surface_texture: texture_2d<f32>; // shading, roughness, metal
@group(1) @binding(5) var emissive_texture: texture_2d<f32>;
@group(1) @binding(6) var height_texture: texture_2d<f32>; // white is high

struct VertexIn {
    @location(0) position: vec3<f32>,
    // See `unfold`.
    @location(1) normal: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(9) color: vec4<f32>,
};

struct InstanceIn {
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) color: vec4<f32>,
    // Part of the picture for sprites. For meshes: first bone, number of the
    // thing in two bytes, how much it blends.
    @location(8) region: vec4<f32>,
};

struct BonesIn {
    @location(10) bones: vec4<u32>,
    @location(11) weights: vec4<f32>,
};

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Centroid keeps edge pixels from reading past the image and wrapping around.
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    // Where the object is.
    @location(4) origin: vec3<f32>,
    // The same place on the image as `uv`, but where `world` is.
    @location(5) spot: vec2<f32>,
};

// ---------------------------------------------------------------- helpers

fn model_matrix(i: InstanceIn) -> mat4x4<f32> {
    return mat4x4<f32>(i.m0, i.m1, i.m2, i.m3);
}

fn bone_row(index: u32) -> vec4<f32> {
    return textureLoad(bone_texture, vec2<i32>(i32(index % 1024u), i32(index / 1024u)), 0);
}

// Where the bones put a vertex. The instance tells where its bones start.
fn skin_matrix(i: InstanceIn, b: BonesIn) -> mat4x4<f32> {
    let first = u32(i.region.x);
    let weights = b.weights / max(dot(b.weights, vec4<f32>(1.0)), 0.0001);
    var x = vec4<f32>(0.0);
    var y = vec4<f32>(0.0);
    var z = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let weight = weights[k];
        if weight > 0.0 {
            let start = first + b.bones[k] * 3u;
            x += bone_row(start) * weight;
            y += bone_row(start + 1u) * weight;
            z += bone_row(start + 2u) * weight;
        }
    }
    return transpose(mat4x4<f32>(x, y, z, vec4<f32>(0.0, 0.0, 0.0, 1.0)));
}

// Correct for uneven and negative scale without needing an inverse matrix.
// The normal of a point of a mesh, which `packed.rs` folded onto a square.
fn unfold(place: vec2<f32>) -> vec3<f32> {
    let height = 1.0 - abs(place.x) - abs(place.y);
    let under = max(-height, 0.0);
    let side = select(vec2<f32>(under), vec2<f32>(-under), place >= vec2<f32>(0.0));
    return normalize(vec3<f32>(place + side, height));
}

fn world_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let x = m[0].xyz;
    let y = m[1].xyz;
    let z = m[2].xyz;
    let mirrored = dot(x, cross(y, z)) < 0.0;
    return select(1.0, -1.0, mirrored)
        * normalize(cross(y, z) * n.x + cross(z, x) * n.y + cross(x, y) * n.z);
}

// A random number for every whole cell, also with an offset that is not whole.
fn hash2(p: vec2<f32>) -> f32 {
    return textureLoad(noise_map, vec2<i32>(floor(p + 0.05)) & vec2<i32>(255), 0).x;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    // The cell itself, the one right of it, and the two below.
    let c = textureLoad(noise_map, vec2<i32>(i) & vec2<i32>(255), 0);
    return mix(mix(c.x, c.y, u.x), mix(c.z, c.w, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 17.0) * 0.3 + noise(p * 4.3 + 41.0) * 0.15;
}

// How film shows light: bright things get paler, and nothing gets brighter than
// white. "ACES curve fit" by Krzysztof Narkowicz.
fn film(light: vec3<f32>) -> vec3<f32> {
    if globals.light_above.w > 0.5 {
        return light;
    }
    let x = light * 0.8;
    return (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
}

// The light that `film` shows as white.
const WHITE: f32 = 9.052;
// The most that a picture with true light holds, as `store_light` writes it.
const BRIGHTEST: f32 = 4.0;

// The light that `film` makes this of.
fn light_behind(shown: vec3<f32>) -> vec3<f32> {
    if globals.light_above.w > 0.5 {
        return shown;
    }
    let y = min(shown, vec3<f32>(1.0));
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    return (sqrt(b * b + 0.56 * a * y) - b) / (1.6 * a);
}

// Whether the picture that is being drawn keeps how bright things really are.
// `fs_finish` turns it into one for the screen. Without that, shaders write what
// the screen shows, and everything above white is white.
fn keeps_light() -> bool {
    return globals.detail.w > 0.5;
}

// Light the way pictures keep it: as film would show it, so that see-through
// things and smooth edges look the same whether or not a picture keeps true
// light. What is brighter than white goes on above 1, where film would stop.
// `stored_light` gives the light back.
fn store_light(light: vec3<f32>) -> vec3<f32> {
    let shown = film(light);
    if !keeps_light() {
        return clamp(shown, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let above = sqrt(max(light, vec3<f32>(0.0)) / WHITE);
    if globals.light_above.w > 0.5 {
        return clamp(light, vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
    }
    return clamp(select(shown, above, light > vec3<f32>(WHITE)), vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
}

fn stored_light(stored: vec3<f32>) -> vec3<f32> {
    let kept = clamp(stored, vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
    if globals.light_above.w > 0.5 {
        return kept;
    }
    return select(light_behind(kept), kept * kept * WHITE, kept > vec3<f32>(1.0));
}

// The picture of the sky. It was made for the screen, so what film does to it
// at the end is taken back here.
fn sky_picture(direction: vec3<f32>) -> vec3<f32> {
    let around = atan2(direction.x, -direction.z) / 6.2831853 + 0.5 + globals.sky_image.x;
    let down = acos(clamp(direction.y, -1.0, 1.0)) / 3.1415927;
    let y = textureSampleLevel(sky_map, sky_sampler, vec2<f32>(around, down), 0.0).rgb;
    return light_behind(y) * globals.sky_more.w;
}

// The sky without clouds.
fn open_sky(direction: vec3<f32>) -> vec3<f32> {
    if globals.sky_more.w > 0.0 {
        return sky_picture(direction);
    }
    let up = clamp(direction.y, 0.0, 1.0);
    var color = mix(globals.horizon.rgb, globals.sky.rgb, pow(up, 0.55));
    let to_sun = globals.sun_direction.xyz;
    let sun = max(dot(direction, to_sun), 0.0);
    if globals.sky_glow.a > 0.0 {
        let flat = normalize(vec2<f32>(direction.x, direction.z) + 0.00001);
        let side = dot(flat, normalize(to_sun.xz + 0.00001)) * 0.5 + 0.5;
        let low = exp(-up * 5.0);
        color = mix(color, globals.sky_glow.rgb * 1.6, clamp(globals.sky_glow.a * low * side * side * side * 0.8, 0.0, 1.0));
        color += globals.sky_glow.rgb * globals.sky_glow.a * pow(sun, 8.0) * 0.35;
    }
    let size = globals.sky_more.x;
    if size > 0.0 {
        let halo = pow(sun, 24.0) * 0.05;
        let disc = pow(sun, 900.0 / (size * size)) * 2.0;
        color += globals.sun_color.rgb * (halo + select(disc, 0.0, globals.sky_more.y > 0.5));
    }
    return color;
}

// Folded noise, or what is left of it when it is blurred: nothing but its middle.
fn cloud_heaps(p: vec2<f32>, blur: f32) -> f32 {
    if blur >= 1.0 {
        return 0.3;
    }
    return mix(abs(noise(p) * 2.0 - 1.0), 0.3, blur);
}

// `blur` is how wide the image is spread, as the clouds count: 0 is sharp.
fn cloud_shape(p: vec2<f32>, blur: f32) -> f32 {
    let bend = vec2<f32>(noise(p * 0.7 + 5.0), noise(p * 0.7 + 71.0)) * 0.9;
    let q = p + bend;
    // Heaps: the finer noises are folded, which makes round edges.
    let heaps = cloud_heaps(q * 2.9 + 17.0, blur * 2.9) * 0.17 + cloud_heaps(q * 6.7 + 41.0, blur * 6.7) * 0.10
        + cloud_heaps(q * 14.9 + 83.0, blur * 14.9) * 0.055 + cloud_heaps(q * 31.0 + 7.0, blur * 31.0) * 0.03;
    return noise(q) * 0.72 + 0.27 - heaps;
}

// Clouds in a direction: their color, and how much of the sky they hide. They
// float in a flat layer that is looked into `looks` times on the way up.
// Rough surfaces see them blurred.
fn clouds(direction: vec3<f32>, looks: f32, roughness: f32) -> vec4<f32> {
    let cover = globals.sky_clouds.x;
    if cover <= 0.0 || direction.y <= 0.0 {
        return vec4<f32>(0.0);
    }
    // The same angle covers more of them, the lower one looks.
    let low = max(direction.y, 0.0) + 0.16;
    let blur = roughness * roughness * 1.6 * globals.sky_clouds.z / (low * low);
    let soft = mix(0.05, 0.3, globals.sky_clouds.y) + min(blur, 1.0) * 0.6;
    // Bent like the sky, or clouds at the horizon would shrink to nothing.
    let flat = direction.xz / (direction.y + 0.16) * 2.6 * globals.sky_clouds.z;
    let wind = vec2<f32>(0.021, 0.009) * globals.camera.w * globals.sky_clouds.w * globals.sky_clouds.z + 40.0;
    let limit = mix(0.86, 0.14, cover);
    let to_sun = globals.sun_direction.xyz;
    let aside = to_sun.xz / max(length(to_sun), 0.001) * 0.32;
    var color = vec3<f32>(0.0);
    var open = 1.0;
    for (var i = 0.0; i < looks; i += 1.0) {
        let h = (i + 0.5) / looks;
        let p = flat * (1.0 + h * 0.07) + wind;
        // Flat below and round on top.
        // The blur also reaches out past their edges.
        let shape = cloud_shape(p, blur) - limit - h * h * 0.16 + min(blur, 1.0) * 0.25;
        if shape <= 0.0 {
            continue;
        }
        let there = smoothstep(0.0, soft, shape);
        // Less cloud on the way to the sun lets more light through.
        let toward = noise(p + aside + 0.35) * 0.6 + noise((p + aside) * 2.3 + 17.0) * 0.4;
        let light = clamp(1.12 - shape * 1.9 + h * 0.25 - (toward - 0.5) * 1.3, 0.0, 1.0);
        let here = mix(globals.sky_shade.rgb, globals.sky_light.rgb, light);
        let hides = 1.0 - pow(1.0 - there * 0.96, 3.0 / looks);
        color += here * hides * open;
        open *= 1.0 - hides;
    }
    var hidden = 1.0 - open;
    if hidden <= 0.001 {
        return vec4<f32>(0.0);
    }
    color /= hidden;
    // The sun shines through thin edges.
    let sun = max(dot(direction, to_sun), 0.0);
    color += globals.sun_color.rgb * pow(sun, 12.0) * (1.0 - hidden) * 0.35;
    // Far away they fade into the haze.
    let haze = exp(-direction.y * 9.0);
    color = mix(color, open_sky(direction), haze * 0.75);
    return vec4<f32>(color, hidden * smoothstep(0.0, 0.07, direction.y));
}

// The sky as it lights things and shows in water and on shiny surfaces.
fn sky_color(direction: vec3<f32>) -> vec3<f32> {
    let color = open_sky(direction);
    let above = clouds(direction, 1.0, 0.0);
    return mix(color, above.rgb, above.a);
}

fn stars(direction: vec3<f32>) -> vec3<f32> {
    // The upper half of the sky, folded open into a square.
    let flat = direction.xz / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let grid = vec2<f32>(flat.x + flat.y, flat.x - flat.y) * 90.0;
    var color = vec3<f32>(0.0);
    for (var layer = 0.0; layer < 2.0; layer += 1.0) {
        let p = grid * (1.0 + layer * 0.83) + layer * 31.7;
        let cell = floor(p);
        let place = vec2<f32>(hash2(cell + 11.0), hash2(cell + 47.0)) * 0.7 + 0.15;
        let rank = hash2(cell + 93.0);
        let bright = pow(rank, 60.0) * 4.0 + pow(rank, 12.0) * 0.45 + pow(rank, 3.0) * 0.05;
        let far = length(p - cell - place);
        let twinkle = 0.75 + 0.25 * sin(globals.camera.w * (1.0 + rank * 3.0) + rank * 80.0);
        let tint = mix(vec3<f32>(0.7, 0.82, 1.0), vec3<f32>(1.0, 0.86, 0.7), hash2(cell + 151.0));
        color += tint * bright * twinkle * smoothstep(0.09 + bright * 0.025, 0.0, far);
    }
    return color;
}

// The moon, with dark plains. The light hides what is behind it.
fn moon(direction: vec3<f32>, behind: vec3<f32>) -> vec3<f32> {
    let to_moon = globals.sun_direction.xyz;
    let side = normalize(cross(to_moon, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(to_moon.y) > 0.98)));
    let radius = 0.03 * globals.sky_more.x;
    let p = vec2<f32>(dot(direction, side), dot(direction, cross(side, to_moon))) / radius;
    let far = length(p);
    if dot(direction, to_moon) < 0.0 || far > 4.0 {
        return behind;
    }
    let plains = smoothstep(0.42, 0.66, fbm(p * 1.6 + 21.0)) * 0.42;
    let face = vec3<f32>(0.92, 0.95, 1.0) * (1.05 - plains) * (1.0 - 0.25 * far * far);
    let glow = vec3<f32>(0.35, 0.45, 0.65) * exp(-max(far - 1.0, 0.0) * 1.6) * 0.28 * smoothstep(4.0, 2.5, far);
    return mix(behind + glow, face, smoothstep(1.03, 0.97, far));
}

// Curtains of light, looked through from below.
fn northern_lights(direction: vec3<f32>, looks: f32) -> vec3<f32> {
    if direction.y < 0.03 {
        return vec3<f32>(0.0);
    }
    var color = vec3<f32>(0.0);
    let time = globals.camera.w;
    for (var i = 0.0; i < looks; i += 1.0) {
        let h = (i + textureLoad(noise_map, vec2<i32>(direction.xz * 9000.0) & vec2<i32>(255), 0).x) / looks;
        let p = direction.xz / (direction.y + 0.12) * (0.9 + h * 0.55);
        let wave = p + vec2<f32>(noise(p * 0.9 + time * 0.03), noise(p * 0.9 + 60.0 - time * 0.02)) * 1.7;
        // A fold is a thin line in smooth noise.
        let fold = 1.0 - abs(noise(wave * vec2<f32>(0.55, 0.9) + 9.0) * 2.0 - 1.0);
        let rays = 0.55 + 0.45 * noise(vec2<f32>(wave.x * 7.0 + time * 0.15, wave.y * 2.0));
        let tone = mix(vec3<f32>(0.10, 1.0, 0.45), vec3<f32>(0.45, 0.18, 0.95), smoothstep(0.15, 0.95, h));
        color += tone * pow(fold, 9.0) * rays * exp(-h * 1.7);
    }
    let near = smoothstep(0.03, 0.25, direction.y);
    return color / looks * 2.4 * near;
}

// The sky as one sees it, with everything in it.
fn full_sky(direction: vec3<f32>) -> vec3<f32> {
    var color = open_sky(direction);
    if globals.sky_more.w <= 0.0 && direction.y > 0.0 {
        let clear = smoothstep(0.0, 0.3, direction.y);
        if globals.sky_light.a > 0.0 {
            color += stars(direction) * globals.sky_light.a * clear;
        }
        if globals.sky_shade.a > 0.0 {
            color += northern_lights(direction, globals.sky_more.z * 2.0) * globals.sky_shade.a;
        }
        if globals.sky_more.y > 0.5 && globals.sky_more.x > 0.0 {
            color = moon(direction, color);
        }
    }
    let above = clouds(direction, globals.sky_more.z, 0.0);
    return mix(color, above.rgb, above.a);
}

fn encode_target(color: vec3<f32>) -> vec3<f32> {
    if globals.sky.a < 0.5 {
        return color;
    }
    return select(
        1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - 0.055,
        color * 12.92,
        color <= vec3<f32>(0.0031308));
}

// Daylight that reaches below the surface of the water.
fn water_light() -> vec3<f32> {
    return globals.sun_color.rgb * max(globals.sun_direction.y, 0.0) * 0.28
        + globals.horizon.rgb * globals.counts.y * 0.6;
}

// What one sees under water when nothing is near: brighter towards the surface.
fn water_haze(direction: vec3<f32>) -> vec3<f32> {
    let below = max(globals.water.x - globals.camera.y, 0.0);
    let up = clamp(direction.y * 0.5 + 0.5, 0.0, 1.0);
    let body = mix(globals.water_deep.rgb, globals.water_color.rgb, 0.3 + 0.7 * up * up);
    return body * water_light() * (0.35 + 0.65 * exp(-below * 0.25));
}

// Water swallows red light first, then everything fades into the haze.
fn under_water(color: vec3<f32>, offset: vec3<f32>) -> vec3<f32> {
    let distance = length(offset);
    let reach = max(globals.water.y, 0.1);
    let kept = exp(-distance / reach * vec3<f32>(1.1, 0.42, 0.34));
    let haze = 1.0 - exp(-distance / (reach * 2.2));
    return mix(color * kept, water_haze(offset / max(distance, 0.0001)), haze);
}

// How deep below the waves the glass of the camera is where it looks in this
// direction. Negative above them. Waves pass over the glass, so one picture
// can be under water in its lower part and above it in the rest.
fn lens_depth(direction: vec3<f32>) -> f32 {
    if globals.counts.w < 0.5 {
        return -1.0;
    }
    // The glass is where the picture starts, which is also where it cuts off
    // the surface of the water. Any other place would give a second line next
    // to that cut.
    let ahead = globals.view_proj * vec4<f32>(globals.camera.xyz + direction, 1.0);
    let glass = globals.inv_view_proj * vec4<f32>(ahead.xy / max(ahead.w, 0.0001), 0.0, 1.0);
    let place = glass.xyz / glass.w;
    let area = globals.water_area;
    if place.x < area.x || place.z < area.y || place.x > area.z || place.z > area.w {
        return -1.0;
    }
    let size = max(globals.water_waves.z, 0.01);
    let wave = waves(place.xz / size, globals.camera.w * globals.water_waves.y, 0.0).x;
    return globals.water.x + wave * globals.water_waves.x - place.y;
}

// How much of what is seen is fog.
fn fog_share(distance: f32) -> f32 {
    if globals.fog.x > 1.5 {
        return smoothstep(globals.fog.y, globals.fog.z, distance);
    }
    let thick = distance * globals.horizon.a;
    return 1.0 - exp(-select(thick, thick * thick, globals.fog.x > 0.5));
}

// The lamps that can shine on a place, given out one after the other.
struct NearLamps {
    slices: vec3<i32>, // where the slices of the place begin
    words: i32,        // how many groups of 32 lamps there are
    word: i32,         // the group that is looked at
    left: u32,         // those of the group that were not given out yet
};

const LAMP_SLICES: f32 = 40.0;
const LAMPS_NEAR: f32 = 30.0; // meters, see NEAR in lamps.rs

fn lamps_near(world: vec3<f32>) -> NearLamps {
    let offset = world - globals.camera.xyz;
    let share = offset / (abs(offset) + LAMPS_NEAR) * 0.5 + 0.5;
    let slice = vec3<i32>(clamp(share * LAMP_SLICES, vec3<f32>(0.0), vec3<f32>(LAMP_SLICES - 1.0)));
    let words = (i32(globals.counts.x) + 31) / 32;
    return NearLamps((slice + vec3<i32>(0, 40, 80)) * 2, words, -1, 0u);
}

// The number of the next lamp, or -1 after the last one.
fn next_lamp(near: ptr<function, NearLamps>) -> i32 {
    while (*near).left == 0u {
        (*near).word += 1;
        let word = (*near).word;
        if word >= (*near).words {
            return -1;
        }
        let at = (*near).slices + word / 4;
        let part = word % 4;
        (*near).left = lamps.slices[at.x][part] & lamps.slices[at.y][part] & lamps.slices[at.z][part];
    }
    let left = (*near).left;
    (*near).left = left & (left - 1u);
    // WebGL2 cannot look for a bit, but the exponent of a number tells it.
    let lowest = left & (~left + 1u);
    return (*near).word * 32 + i32(bitcast<u32>(f32(lowest)) >> 23u) - 127;
}

// How much of a lamp's light goes this way: all of it, or what is inside the
// cone of a spotlight.
fn lamp_cone(lamp: PointLight, offset: vec3<f32>) -> f32 {
    return smoothstep(lamp.aim.w, lamp.color.w, -dot(normalize(offset), lamp.aim.xyz));
}

// Adds what lies between the camera and a place, and makes the light ready for
// the picture.
fn finish(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let fog = fog_share(length(offset));
    var fogged = mix(color, globals.horizon.rgb, fog);
    if lens_depth(offset / max(length(offset), 0.0001)) > 0.0 {
        fogged = under_water(color, offset);
    }
    return encode_target(store_light(fogged));
}

// From here to there, the next wider shadow map takes over, as a share of the
// way from the middle of a map to its edge.
const MAP_BLEND: vec2<f32> = vec2<f32>(0.8, 0.95);

// Where something is in a shadow map: from -1 to 1, and its depth.
fn in_shadow_map(world: vec3<f32>, map: i32) -> vec3<f32> {
    let place = (globals.light_view_proj * vec4<f32>(world, 1.0)).xyz;
    let area = globals.shadow_maps[map];
    return vec3<f32>((place.xy - area.xy) * area.z, place.z - area.w);
}

// The sharpest shadow map that shows a place.
fn shadow_map_at(world: vec3<f32>) -> i32 {
    var map = 0;
    for (; map < 3; map++) {
        let place = in_shadow_map(world, map);
        if max(abs(place.x), abs(place.y)) < MAP_BLEND.y || globals.shadow_maps[map + 1].z == 0.0 {
            break;
        }
    }
    return map;
}

// The shadow on a thing whose material may do without.
fn shadow_on(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if material.slant.w > 0.5 {
        return 1.0;
    }
    return shadow(world, normal);
}

fn shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let strength = globals.sun_direction.w * globals.shadows.z;
    if strength <= 0.0 {
        return 1.0;
    }
    // The sampler already blends four pixels, so a spread of zero is still
    // smooth, and looking once is enough.
    let texel = globals.shadows.x * globals.shadows.y;
    let looks = select(9, 1, texel <= 0.0);
    var map = shadow_map_at(world);
    var lit = 0.0;
    // How much is still to be found out: all of it, or what the next map adds.
    var share = 1.0;
    for (var turn = 0; turn < 2; turn++) {
        // A little out of the surface, or it would shade itself.
        let size = 2.0 * globals.shadows.x / globals.shadow_maps[map].z;
        let clip = in_shadow_map(world + normal * (0.01 + size * max(globals.shadows.y, 1.0)), map);
        let uv = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
        var open = 0.0;
        for (var k = 0; k < looks; k++) {
            open += textureSampleCompareLevel(
                shadow_map, shadow_sampler,
                uv + vec2<f32>(f32(k % 3 - 1), f32(k / 3 - 1)) * texel, map, clip.z);
        }
        open /= f32(looks);
        let edge = max(abs(clip.x), abs(clip.y));
        if map == 3 || globals.shadow_maps[min(map + 1, 3)].z == 0.0 {
            // Behind the last map, everything is lit.
            lit += share * mix(open, 1.0, smoothstep(0.85, 1.0, edge));
            break;
        }
        let next = smoothstep(MAP_BLEND.x, MAP_BLEND.y, edge) * share;
        lit += (share - next) * open;
        share = next;
        if share <= 0.0 || turn == 1 {
            lit += share * open;
            break;
        }
        map += 1;
    }
    return mix(1.0, lit, strength);
}

// The distance from the camera that a stored depth stands for.
fn view_depth(depth: f32) -> f32 {
    return (globals.depth.x + globals.depth.y * depth) / (globals.depth.z + globals.depth.w * depth);
}

// The distance of the solid thing behind a pixel. Far away without scene depth.
fn scene_distance(pixel: vec2<f32>) -> f32 {
    if globals.occlusion.z < 0.5 {
        return 100000.0;
    }
    let size = vec2<f32>(textureDimensions(scene_depth));
    return view_depth(textureSampleLevel(scene_depth, depth_sampler, pixel / size, 0.0).x);
}

// How often a mirrored ray is looked at on its way over the screen, how often
// the place where it goes in is halved, and how many meters it is followed.
const MIRROR_STEPS: i32 = 44;
const MIRROR_HALVES: i32 = 9;
const MIRROR_REACH: f32 = 250.0;
// How deep things are taken to be behind what can be seen of them, in meters.
const MIRROR_THICK: f32 = 0.4;
// How far such images look past the rim, as a share of the screen for something
// one meter away.
const MIRROR_INWARDS: f32 = 0.25;
// Surfaces rougher than this mirror nothing.
const MIRROR_ROUGHEST: f32 = 0.45;

// Whether this step of the picture can show mirror images. The first step draws
// what the others read, and has only an image of one pixel in its place.
fn mirrors() -> bool {
    return globals.shadows.w > 0.5 && textureDimensions(scene_color).x > 1u;
}

// What a surface mirrors, found on the screen: follows the mirrored ray until
// it goes behind something in the scene depth, and takes the color there.
// Alpha is 0 when the ray leaves the screen or hits nothing, and the caller
// shows the sky instead. `blur` spreads the image, for surfaces that are not
// quite smooth. The color is finished, as the picture shows it.
fn screen_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    let from_camera = normalize(world - globals.camera.xyz);
    // Seen from under water the picture is too hazy for mirror images.
    if lens_depth(from_camera) > 0.0 {
        return vec4<f32>(0.0);
    }
    let ray = reflect(from_camera, n);
    // Rays that come back towards the camera show things behind it.
    let visible = smoothstep(-0.1, 0.25, dot(ray, from_camera));
    if visible <= 0.0 {
        return vec4<f32>(0.0);
    }
    // The ray as a straight line on the screen, up to the edge of it. Even
    // steps there miss nothing that can be seen, however far away it is.
    let begin = globals.view_proj * vec4<f32>(world + n * 0.03, 1.0);
    let way = globals.view_proj * vec4<f32>(ray, 0.0);
    var reach = MIRROR_REACH;
    if way.w < 0.0 {
        reach = min(reach, (begin.w - 0.1) / -way.w);
    }
    if reach <= 0.0 {
        return vec4<f32>(0.0);
    }
    let end = begin + way * reach;
    let first = begin.xyz / begin.w;
    let line = end.xyz / end.w - first;
    let room = (sign(line.xy) - first.xy) / select(line.xy, vec2<f32>(0.00001), abs(line.xy) < vec2<f32>(0.00001));
    let longest = clamp(min(room.x, room.y), 0.0, 1.0);

    var count = 1;
    var halves = 0;
    var near = 0.0;
    var far = 0.0;
    var in_front = true;
    var hit = vec3<f32>(0.0, 0.0, -1.0);
    for (var k = 0; k < MIRROR_STEPS + MIRROR_HALVES * 2; k++) {
        // Closer together at the start, where things stand on the mirror.
        let part = f32(count) / f32(MIRROR_STEPS);
        let at = select(longest * part * sqrt(part), (near + far) * 0.5, halves > 0);
        let place = first + line * at;
        let uv = place.xy * vec2<f32>(0.5, -0.5) + 0.5;
        let there = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
        // Nothing is behind the sky.
        let behind = select(view_depth(place.z) - view_depth(there), -1.0, there >= 1.0);
        if halves > 0 {
            if behind > 0.0 {
                far = at;
                hit = vec3<f32>(uv, behind);
            } else {
                near = at;
            }
            halves -= 1;
            if halves > 0 {
                continue;
            }
            // Far behind means that the ray passed behind something, not into it.
            if hit.z < MIRROR_THICK * 2.0 {
                break;
            }
            hit.z = -1.0;
            near = far;
            in_front = false;
        } else if behind > 0.0 && in_front {
            far = at;
            hit = vec3<f32>(uv, behind);
            halves = MIRROR_HALVES;
            continue;
        } else {
            in_front = behind <= 0.0;
            near = at;
        }
        count += 1;
        if count > MIRROR_STEPS {
            break;
        }
    }
    if hit.z < 0.0 || halves > 0 {
        return vec4<f32>(0.0);
    }
    // Things have no back on the screen. Close behind their rim, the image goes
    // on for a bit instead of ending there.
    let solid = 1.0 - smoothstep(MIRROR_THICK, MIRROR_THICK * 2.0, hit.z);
    // How many meters away the thing is, for the blur.
    let travelled = distance(scene_place(hit.xy).world, world);
    // Such a ray stops at the very rim, where shiny things have the color of
    // the sky. What it would see is further in.
    let inwards = normalize(line.xy * vec2<f32>(0.5, -0.5) + 0.000001);
    let rim = scene_place(hit.xy).distance;
    let further = hit.xy + inwards * MIRROR_INWARDS / max(rim, 2.0) * smoothstep(0.02, 0.06, hit.z);
    let deeper = view_depth(textureSampleLevel(scene_depth, depth_sampler, further, 0.0).x);
    let same_thing = deeper < rim + 0.3;
    let uv = select(hit.xy, further, same_thing);
    // Images fade out towards the edge of the screen, where they would end.
    let edge = min(uv, 1.0 - uv);
    let inside = smoothstep(0.0, 0.07, edge.x) * smoothstep(0.0, 0.07, edge.y);
    let spread = blur * (0.004 + 0.02 * clamp(travelled * 0.1, 0.0, 1.0));
    var color = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    if spread > 0.0 {
        color = (color
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread, spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread * 0.6, spread), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread, -spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread * 0.6, -spread), 0.0).rgb) / 5.0;
    }
    return vec4<f32>(color, inside * visible * solid);
}

// Half of the distances in the alpha of extra_map are nearer than this.
const AROUND_HALF: f32 = 8.0;

struct AroundPlace {
    uv: vec2<f32>,
    middle: vec3<f32>, // where it was seen from
    away: f32,
    there: f32,
};

// What the picture of the surroundings shows in one direction.
fn look_around(direction: vec3<f32>) -> AroundPlace {
    let a = abs(direction);
    var side = 0;
    var ahead = vec3<f32>(sign(direction.x), 0.0, 0.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if a.y >= a.x && a.y >= a.z {
        side = 4;
        ahead = vec3<f32>(0.0, sign(direction.y), 0.0);
        up = vec3<f32>(0.0, 0.0, 1.0);
    } else if a.z > a.x {
        side = 2;
        ahead = vec3<f32>(0.0, 0.0, sign(direction.z));
    }
    if ahead.x + ahead.y + ahead.z < 0.0 {
        side += 1;
    }
    let size = vec2<f32>(textureDimensions(extra_map));
    let pixels = globals.mirror[1].y * 0.5;
    let right = cross(ahead, up);
    // Each side has a rim of one pixel.
    let at = vec2<f32>(dot(direction, right), -dot(direction, up))
        / max(dot(direction, ahead), 0.0001) * (0.5 - 1.0 / pixels) + 0.5;
    let corner = vec2<f32>(f32(side % 3), f32(side / 3));
    var out: AroundPlace;
    out.uv = (corner + at) * pixels / size;
    // Not blended: between something and the sky there is nothing half as far.
    let pixel = clamp(vec2<i32>(out.uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
    let seen = textureLoad(extra_map, pixel, 0).a;
    out.middle = globals.around[side].xyz;
    out.there = globals.around[side].w;
    out.away = AROUND_HALF * seen / max(1.0 - seen, 0.001);
    return out;
}

// The color of a place in the picture of the surroundings, blended only with
// pixels that are not far behind it. Alpha fades out at the edges of things,
// which would have steps otherwise.
fn around_color(hit: AroundPlace) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(extra_map));
    let at = hit.uv * vec2<f32>(size) - 0.5;
    let part = fract(at);
    let limit = hit.away * 1.25 + 0.5;
    let farthest = limit / (limit + AROUND_HALF);
    var all = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let step = vec2<i32>(k & 1, k >> 1u);
        let pixel = clamp(vec2<i32>(floor(at)) + step, vec2<i32>(0), size - 1);
        let seen = textureLoad(extra_map, pixel, 0);
        let weights = mix(1.0 - part, part, vec2<f32>(step));
        let weight = weights.x * weights.y * select(0.0, 1.0, seen.a <= farthest);
        all += vec4<f32>(seen.rgb, 1.0) * weight;
    }
    return vec4<f32>(all.rgb / max(all.a, 0.0001), smoothstep(0.45, 0.95, all.a));
}

// How often a mirrored ray is compared with the surroundings, and how often the
// place where it meets something is halved.
const AROUND_STEPS: i32 = 28;
const AROUND_HALVES: i32 = 5;
// Things go on for so many meters behind what was seen of them, fading out.
const AROUND_THICK: f32 = 0.25;
// How far the roughest surface spreads the picture, as a share of one side.
const AROUND_SPREAD: f32 = 0.03;

// The same for rough surfaces, which see everything blurred.
fn around_blurred(hit: AroundPlace, blur: f32) -> vec4<f32> {
    let middle = around_color(hit);
    let spread = blur * AROUND_SPREAD * globals.mirror[1].y * 0.5;
    if spread < 0.7 {
        return middle;
    }
    let size = vec2<f32>(textureDimensions(extra_map));
    var all = vec4<f32>(middle.rgb, 1.0) * middle.a;
    var turn = vec2<f32>(0.92, 0.39);
    for (var k = 0; k < 6; k++) {
        var other = hit;
        other.uv += turn * spread * select(1.0, 0.5, (k & 1) == 0) / size;
        let seen = around_color(other);
        all += vec4<f32>(seen.rgb, 1.0) * seen.a;
        turn = vec2<f32>(turn.x * 0.5 - turn.y * 0.866, turn.x * 0.866 + turn.y * 0.5);
    }
    return vec4<f32>(all.rgb / max(all.a, 0.0001), all.a / 7.0);
}

// What a surface mirrors of the surroundings of the camera. Alpha is 0 where
// that is only sky. The surroundings were seen from the camera and not from the
// surface, so this follows the ray until it is behind something.
fn around_image(world: vec3<f32>, ray: vec3<f32>, blur: f32) -> vec4<f32> {
    // The first side is the first one that is drawn.
    if globals.around[0].w == 0.0 {
        return vec4<f32>(0.0);
    }
    let start = world - globals.camera.xyz;
    let near = max(length(start), 0.01);
    // Even steps of the angle under which the camera sees places on the ray.
    let whole = acos(clamp(dot(start / near, ray), -0.9999, 0.9999));
    var middle = globals.camera.xyz;
    var place: AroundPlace;
    var hit: AroundPlace;
    var deep = 0.0;
    var low = 0.0;
    var high = 0.0;
    var in_front = true;
    var thick = 0.0;
    var found = false;
    var halves = 0;
    var count = 1;
    for (var k = 0; k < AROUND_STEPS + AROUND_HALVES * 2; k++) {
        let part = select(f32(count) / f32(AROUND_STEPS), (low + high) * 0.5, halves > 0);
        let angle = whole * min(part, 0.998);
        let at = world + ray * near * sin(angle) / sin(whole - angle);
        place = look_around(normalize(at - middle));
        middle = place.middle;
        let behind = distance(at, middle) - place.away * 1.02 - 0.04;
        if halves > 0 {
            if behind > 0.0 {
                high = part;
                hit = place;
                deep = behind;
            } else {
                low = part;
            }
            halves -= 1;
            if halves > 0 {
                continue;
            }
            // Far behind means that the ray passed behind something.
            thick = hit.away * 0.04 + 0.1;
            if deep < thick + AROUND_THICK {
                found = true;
                break;
            }
            in_front = false;
        } else if behind > 0.0 && in_front {
            high = part;
            hit = place;
            deep = behind;
            halves = AROUND_HALVES;
            continue;
        } else {
            in_front = behind <= 0.0;
            low = part;
        }
        count += 1;
        if count > AROUND_STEPS {
            break;
        }
    }
    if !found {
        return vec4<f32>(0.0);
    }
    // Out here and not in the loop: the older compiler of DirectX 12 writes out
    // loops that have others inside, and gives up on this one.
    let seen = around_blurred(hit, blur);
    let solid = 1.0 - smoothstep(thick, thick + AROUND_THICK, deep);
    return vec4<f32>(seen.rgb, hit.there * seen.a * solid);
}

// The image of the flat mirror at a place in its pixels. Blended by hand, because
// the map cannot be read smoothly everywhere.
fn flat_color(at: vec2<f32>) -> vec3<f32> {
    let part = globals.mirror[1];
    let place = clamp(at, vec2<f32>(0.5), part.zw - 0.5) - 0.5;
    let low = vec2<i32>(floor(place));
    let high = min(low + 1, vec2<i32>(part.zw) - 1);
    let corner = vec2<i32>(part.xy);
    let share = fract(place);
    let top = mix(textureLoad(extra_map, corner + low, 0).rgb,
        textureLoad(extra_map, corner + vec2<i32>(high.x, low.y), 0).rgb, share.x);
    let bottom = mix(textureLoad(extra_map, corner + vec2<i32>(low.x, high.y), 0).rgb,
        textureLoad(extra_map, corner + high, 0).rgb, share.x);
    return mix(top, bottom, share.y);
}

// How far bumps move the image of the flat mirror, in meters, and how far the
// roughest surface spreads it, as a share of the picture's height.
const FLAT_BUMPS: f32 = 2.0;
const FLAT_SPREAD: f32 = 0.012;

// What the flat mirror shows: the scene as it is seen from behind it. Alpha is 0
// for everything that does not lie in its plane.
fn flat_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    if globals.mirror[2].y < 0.5 {
        return vec4<f32>(0.0);
    }
    let plane = globals.mirror[0];
    let away = abs(dot(plane.xyz, world) + plane.w) / globals.mirror[2].x;
    let there = (1.0 - smoothstep(0.5, 1.0, away)) * smoothstep(0.75, 0.9, dot(n, plane.xyz));
    if there <= 0.0 {
        return vec4<f32>(0.0);
    }
    let bump = n - plane.xyz * dot(n, plane.xyz);
    let seen = globals.view_proj * vec4<f32>(world + bump * FLAT_BUMPS, 1.0);
    // The camera behind it does not exchange left and right, as mirrors do.
    let size = globals.mirror[1].zw;
    let at = (vec2<f32>(0.5) - seen.xy / max(seen.w, 0.001) * 0.5) * size;
    let spread = blur * FLAT_SPREAD * size.y;
    var color = flat_color(at);
    if spread > 0.3 {
        color = (color
            + flat_color(at + vec2<f32>(spread, spread * 0.6))
            + flat_color(at + vec2<f32>(-spread * 0.6, spread))
            + flat_color(at + vec2<f32>(-spread, -spread * 0.6))
            + flat_color(at + vec2<f32>(spread * 0.6, -spread))) / 5.0;
    }
    return vec4<f32>(color, there);
}

// What a surface mirrors: what is on the screen as sharp as there, and the rest
// from the small picture of the surroundings. See screen_image for the rest.
fn mirror_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    let flat_one = flat_image(world, n, blur);
    if flat_one.a >= 0.999 {
        return flat_one;
    }
    var near = screen_image(world, n, blur);
    near = vec4<f32>(mix(near.rgb, flat_one.rgb, flat_one.a), max(near.a, flat_one.a));
    let from_camera = normalize(world - globals.camera.xyz);
    if near.a >= 0.999 || lens_depth(from_camera) > 0.0 {
        return near;
    }
    let other = around_image(world, reflect(from_camera, n), blur);
    let rest = (1.0 - near.a) * other.a;
    let all = near.a + rest;
    return vec4<f32>((near.rgb * near.a + other.rgb * rest) / max(all, 0.0001), all);
}

// Takes over one side of the surroundings, with the distance of everything.
@fragment
fn fs_around(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let color = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    let place = scene_place(uv);
    let away = distance(place.world, globals.camera.xyz);
    let is_sky = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x >= 1.0;
    // Single glaring points would sparkle in a picture this small.
    return vec4<f32>(min(color, vec3<f32>(8.0)), select(away / (away + AROUND_HALF), 1.0, is_sky));
}

// How open the place behind a pixel is: 1 in the open, less in corners and
// next to things. Worked out once for the whole picture, see fs_occlusion.
fn openness_at(pixel: vec2<f32>) -> f32 {
    let strength = globals.occlusion.x * globals.occlusion.w;
    if strength <= 0.0 {
        return 1.0;
    }
    let size = vec2<f32>(textureDimensions(occlusion_map));
    let open = textureSampleLevel(occlusion_map, trail_sampler, pixel / size, 0.0).r;
    // Squared, so that half hidden places are clearly darker than open ones.
    return 1.0 - strength * (1.0 - open * open);
}

// The bright net that waves throw on the ground below them.
fn light_pattern(world: vec3<f32>) -> f32 {
    let below = globals.water.x - world.y;
    let area = globals.water_area;
    let inside = world.x > area.x && world.z > area.y && world.x < area.z && world.z < area.w;
    if globals.water.w < 0.5 || below <= 0.0 || !inside || low_poly() || globals.detail.x < 1.5 {
        return 0.0;
    }
    let t = globals.camera.w;
    // Follows the sunlight down, so that it does not slide over slopes.
    let p = world.xz + globals.sun_direction.xz / max(globals.sun_direction.y, 0.2) * below;
    let bend = vec2<f32>(fbm(p * 0.9 + t * 0.21), fbm(p * 0.9 - t * 0.17 + 7.0)) * 0.7;
    let a = 1.0 - smoothstep(0.0, 0.22, cracks(p * 1.15 + bend + vec2<f32>(t * 0.13, t * 0.07)));
    let b = 1.0 - smoothstep(0.0, 0.26, cracks(p * 0.85 - bend + vec2<f32>(-t * 0.09, t * 0.11) + 3.7));
    let net = a * b * 3.0 + min(a, b) * 0.8;
    // None right at the surface, and less the deeper it is.
    return net * smoothstep(0.0, 0.35, below) * exp(-below * 0.22) * globals.water.z;
}

fn light_term(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness: f32,
) -> vec3<f32> {
    let h = normalize(v + l);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.001);
    let nh = max(dot(n, h), 0.0);
    let a = roughness * roughness;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / (3.14159 * d * d + 0.00001);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let visibility = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    let diffuse = (1.0 - fresnel) * (1.0 - metallic) * base / 3.14159;
    return (diffuse + distribution * visibility * fresnel) * nl;
}

// How much of the corner shade also dims lamps and the sun.
const DIRECT_SHADE: f32 = 0.45;

// How much sun a place gets that lies between bumps of its own surface.
var<private> bump_sun: f32 = 1.0;

// How much of the sky a place sees. Lamps shine there all the same.
var<private> sky_share: f32 = 1.0;

fn shade(
    world: vec3<f32>, n: vec3<f32>, geometric: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness_in: f32, openness: f32,
) -> vec3<f32> {
    let roughness = clamp(roughness_in, 0.045, 1.0);
    let v = normalize(globals.camera.xyz - world);
    var color = vec3<f32>(0.0);
    // Sides that turn away from the sun need no shadow.
    if dot(n, globals.sun_direction.xyz) > 0.0 {
        color = light_term(n, v, globals.sun_direction.xyz, base, metallic, roughness)
            * globals.sun_color.rgb * shadow_on(world, geometric) * bump_sun * (1.0 + light_pattern(world));
    }

    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.01);
        let ratio = distance2 / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        color += light_term(n, v, normalize(offset), base, metallic, roughness)
            * light.color.rgb * window * window * lamp_cone(light, offset) / distance2;
    }

    // Corners also get a little less direct light. That is not how light
    // works, but without it shade only shows where the sun does not reach.
    color *= mix(1.0, openness, DIRECT_SHADE);

    // Light from the sky above and the ground below.
    let irradiance = mix(globals.light_below.rgb, globals.light_above.rgb, n.y * 0.5 + 0.5);
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let nv = max(dot(n, v), 0.0);
    let fresnel = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(1.0 - nv, 5.0);
    let mirrored = reflect(-v, n);
    var reflected = open_sky(mirrored);
    // Nobody sees clouds in rough things, and they cost more than all of the
    // light. The fewer looks into the clouds, the smoother it has to be.
    let clouded = 1.0 - smoothstep(0.6, 0.8, roughness + select(0.0, 0.3, globals.sky_more.z < 4.0));
    if clouded > 0.0 {
        let above = clouds(mirrored, 1.0, roughness);
        reflected = mix(reflected, above.rgb, above.a * clouded);
    }
    // Light that is set by hand has nothing in it to be mirrored.
    let around = irradiance * select(1.0, globals.counts.y, globals.fog.w > 0.5);
    reflected = mix(reflected * globals.counts.y, around, roughness);
    color += (irradiance * base * (1.0 - metallic) + reflected * fresnel) * openness * sky_share;
    return color;
}

// ---------------------------------------------------------------- shadows

// The shadow maps are drawn with the programs for the scene depth below, as
// the sun sees things.

// Starts a shadow map with the kept shadows of still things.
@group(0) @binding(15) var still_shadows: texture_2d_array<f32>;

@fragment
fn fs_still_shadows(in: SkyVaryings) -> @builtin(frag_depth) f32 {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    return textureSampleLevel(still_shadows, depth_sampler, uv, i32(globals.shadows.w), 0.0).r;
}

struct CutoutVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) @interpolate(flat) object: vec3<f32>,
    @location(3) world: vec3<f32>,
};

// How much of a pixel the planes of the material leave of it.
fn cut_share(world: vec3<f32>) -> f32 {
    let across = dpdx(world);
    let down = dpdy(world);
    // Faces that are seen from the side change a lot from pixel to pixel.
    let pixel = 1.5 / pixels_per_meter(distance(world, globals.camera.xyz));
    var share = 1.0;
    for (var k = 0; k < i32(material.slant.z); k++) {
        let plane = material.cuts[k];
        let step = clamp(abs(dot(plane.xyz, across)) + abs(dot(plane.xyz, down)), 0.00001, pixel);
        share = min(share, clamp((dot(plane.xyz, world) + plane.w) / step + 0.5, 0.0, 1.0));
    }
    return share;
}

// Whether one of the planes takes this place away.
fn is_cut(world: vec3<f32>) -> bool {
    // Those that are not used are 0 and take nothing away. A loop here took
    // everything away in browsers with WebGL.
    let at = vec4<f32>(world, 1.0);
    let first = min(dot(material.cuts[0], at), dot(material.cuts[1], at));
    let second = min(dot(material.cuts[2], at), dot(material.cuts[3], at));
    return min(first, second) < 0.0;
}

fn cutout_left_out(in: CutoutVaryings) -> bool {
    let alpha = textureSample(color_texture, color_sampler, in.uv).a * in.alpha;
    return (material.options.x > 0.0 && alpha < material.options.x) || is_cut(in.world);
}

@fragment
fn fs_depth_cutout(in: CutoutVaryings) {
    if cutout_left_out(in) {
        discard;
    }
}

// ------------------------------------------------------------ scene depth

// Solid things as the camera sees them, drawn before the picture. Later
// shaders read it to find corners and to know how deep water is.

@vertex
fn vs_depth(v: VertexIn, i: InstanceIn) -> @builtin(position) vec4<f32> {
    return globals.view_proj * model_matrix(i) * vec4<f32>(v.position, 1.0);
}

@vertex
fn vs_depth_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> @builtin(position) vec4<f32> {
    return globals.view_proj * skin_matrix(i, b) * vec4<f32>(v.position, 1.0);
}

// Lets leaves with holes between them sway in the wind, see
// Material::with_sway. Higher and further out they move more.
fn swayed(world: vec3<f32>, foot: vec3<f32>) -> vec3<f32> {
    let sway = material.emissive.w;
    if material.options.x <= 0.0 || sway <= 0.0 {
        return world;
    }
    let t = globals.camera.w;
    let height = max(world.y - foot.y, 0.0) * 0.25;
    let phase = dot(foot.xz, vec2<f32>(0.37, 0.61));
    // The whole crown leans in slow gusts, and its ends flutter.
    let gust = sin(t * 0.9 + phase) * 0.6 + sin(t * 1.7 + phase * 2.3) * 0.4;
    let ends = dot(world, vec3<f32>(1.9, 2.7, 2.3));
    let flutter = sin(t * 2.6 + ends) * min(length(world.xz - foot.xz), 2.0) * 0.35;
    let bend = sway * (gust + 0.35) * height * height;
    var place = world + vec3<f32>(bend * 0.85, sway * flutter, bend * 0.5);
    // Low leaves give way to whoever walks through them. Wood has no holes, only
    // a limit so low that nothing is below it, and stays where it is.
    let near_ground = select(0.0, 1.0 - smoothstep(0.8, 1.8, world.y - foot.y), material.options.x > 0.01);
    if near_ground > 0.0 {
        for (var k = 0u; k < u32(globals.counts.z); k++) {
            let presence = globals.presences[k];
            let offset = world - presence.xyz;
            let push = 1.0 - smoothstep(0.0, presence.w + 0.35, length(offset));
            let away = offset.xz / max(length(offset.xz), 0.01);
            place += vec3<f32>(away.x, -0.35, away.y) * push * near_ground * 0.4;
        }
    }
    return place;
}

// Where a point is on the images of its material.
fn shown_uv(uv: vec2<f32>) -> vec2<f32> {
    return uv * material.uv.xy + uv.yx * material.slant.xy + material.uv.zw;
}

fn cutout_depth(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> CutoutVaryings {
    var out: CutoutVaryings;
    let world = swayed((m * vec4<f32>(v.position, 1.0)).xyz, i.m3.xyz);
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.uv = shown_uv(v.uv);
    out.alpha = v.color.a * i.color.a * material.color.a;
    out.object = i.region.yzw;
    out.world = world;
    return out;
}

@vertex
fn vs_depth_cutout(v: VertexIn, i: InstanceIn) -> CutoutVaryings {
    return cutout_depth(v, i, model_matrix(i));
}

@vertex
fn vs_depth_cutout_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> CutoutVaryings {
    return cutout_depth(v, i, skin_matrix(i, b));
}

// The same, and which thing is there.

struct ObjectVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) object: vec3<f32>,
};

@vertex
fn vs_object(v: VertexIn, i: InstanceIn) -> ObjectVaryings {
    var out: ObjectVaryings;
    out.clip = globals.view_proj * model_matrix(i) * vec4<f32>(v.position, 1.0);
    out.object = i.region.yzw;
    return out;
}

@vertex
fn vs_object_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> ObjectVaryings {
    var out: ObjectVaryings;
    out.clip = globals.view_proj * skin_matrix(i, b) * vec4<f32>(v.position, 1.0);
    out.object = i.region.yzw;
    return out;
}

@fragment
fn fs_object(in: ObjectVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(in.object, 1.0);
}

@fragment
fn fs_object_cutout(in: CutoutVaryings) -> @location(0) vec4<f32> {
    if cutout_left_out(in) {
        discard;
    }
    return vec4<f32>(in.object, 1.0);
}

// Blades have no edge to blend.
@fragment
fn fs_no_object() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

// ----------------------------------------------------------- corner shade

// Ambient occlusion: for every pixel, how open the place behind it is. Read
// from the scene depth alone, then blurred, then used by the shaders of the
// picture.

// Places looked at around every pixel.
const OCCLUSION_COUNT: i32 = 10;
// The pattern of turns repeats after this many pixels, and the blur is as wide.
const OCCLUSION_TILE: i32 = 4;

struct ScenePlace {
    world: vec3<f32>,
    distance: f32,
};

// What the scene depth holds at a point of the screen, 0 to 1 from the top left.
fn scene_place(uv: vec2<f32>) -> ScenePlace {
    var out: ScenePlace;
    let depth = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
    let ndc = vec3<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth);
    let far = globals.inv_view_proj * vec4<f32>(ndc, 1.0);
    out.world = far.xyz / far.w;
    out.distance = view_depth(depth);
    return out;
}

@fragment
fn fs_occlusion(in: SkyVaryings) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene_depth));
    let uv = in.clip.xy / size;
    let depth = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
    if depth >= 0.999999 {
        return vec4<f32>(1.0);
    }
    let here = scene_place(uv);
    // The direction the surface faces, from its neighbors. On each axis the
    // neighbor that is nearer in depth belongs to the same surface.
    let step_x = vec2<f32>(1.0 / size.x, 0.0);
    let step_y = vec2<f32>(0.0, 1.0 / size.y);
    let left = scene_place(uv - step_x);
    let right = scene_place(uv + step_x);
    let up = scene_place(uv - step_y);
    let down = scene_place(uv + step_y);
    let along_x = select(right.world - here.world, here.world - left.world,
        abs(left.distance - here.distance) < abs(right.distance - here.distance));
    let along_y = select(down.world - here.world, here.world - up.world,
        abs(up.distance - here.distance) < abs(down.distance - here.distance));
    var n = normalize(cross(along_y, along_x));
    if dot(n, globals.camera.xyz - here.world) < 0.0 {
        n = -n;
    }

    let radius = globals.occlusion.y;
    let helper = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.7);
    let side = normalize(cross(n, helper));
    let forward = cross(n, side);
    // Every pixel of a tile turns the places by another angle. The blur over
    // one tile then sees all of them.
    let cell = vec2<i32>(in.clip.xy) % OCCLUSION_TILE;
    let tiles = OCCLUSION_TILE * OCCLUSION_TILE;
    let turn = f32((cell.x + cell.y * OCCLUSION_TILE) * 7 % tiles) / f32(tiles) * 6.2832;
    var hidden = 0.0;
    for (var k = 0; k < OCCLUSION_COUNT; k++) {
        let share = (f32(k) + 0.5) / f32(OCCLUSION_COUNT);
        // The golden angle spreads the places evenly.
        let angle = turn + f32(k) * 2.39996;
        let flat = sqrt(share) * 0.92;
        let direction = (side * cos(angle) + forward * sin(angle)) * flat
            + n * sqrt(1.0 - flat * flat);
        let place = here.world + direction * radius * mix(0.25, 1.0, share);
        let clip = globals.view_proj * vec4<f32>(place, 1.0);
        let ndc = clip.xyz / clip.w;
        let at = clamp(ndc.xy * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        let gap = view_depth(ndc.z)
            - view_depth(textureSampleLevel(scene_depth, depth_sampler, at, 0.0).x);
        // Things far in front are not near this place, they only cover it.
        hidden += step(radius * 0.04, gap) * (1.0 - smoothstep(radius, radius * 2.5, gap));
    }
    return vec4<f32>(vec3<f32>(1.0 - hidden / f32(OCCLUSION_COUNT)), 1.0);
}

// Evens out the grain. Pixels at another depth belong to something else and
// count less, so shade does not leak over edges.
@fragment
fn fs_occlusion_blur(in: SkyVaryings) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene_depth));
    let center = scene_distance(in.clip.xy);
    let reach = center * 0.02 + globals.occlusion.y * 0.5;
    let low = vec2<f32>(0.5) / size;
    var sum = 0.0;
    var weight = 0.0;
    for (var y = 0; y < OCCLUSION_TILE; y++) {
        for (var x = 0; x < OCCLUSION_TILE; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) - f32(OCCLUSION_TILE - 1) * 0.5;
            let at = clamp((in.clip.xy + offset) / size, low, 1.0 - low);
            let distance = view_depth(textureSampleLevel(scene_depth, depth_sampler, at, 0.0).x);
            let w = max(1.0 - abs(distance - center) / reach, 0.0) + 0.001;
            sum += textureSampleLevel(color_texture, color_sampler, at, 0.0).r * w;
            weight += w;
        }
    }
    return vec4<f32>(vec3<f32>(sum / weight), 1.0);
}

// ------------------------------------------------------------- soft edges

// Where two things touch, their colors run into each other: at the seam both
// sides are an even mix, and further away each side is itself again. The color
// that comes over is the one as far on the other side of the seam, like a
// mirror image, so that its pattern goes on instead of being smeared. It is
// the finished color with its light and shadow, so those run over too.
//
// What stands takes on more of what lies flat than the other way round: sand
// climbs up a rock, and the rock leaves only a little color in the sand. Both
// sides work out the same share, so they still meet in one color.

fn object_at(pixel: vec2<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(object_map));
    let at = clamp(vec2<i32>(floor(pixel)), vec2<i32>(0), size - 1);
    return textureLoad(object_map, at, 0).rgb;
}

fn is_other(here: vec2<f32>, there: vec2<f32>) -> bool {
    let apart = abs(here - there);
    return max(there.x, there.y) > 0.001 && max(apart.x, apart.y) > 0.001;
}

// How many pixels a meter takes up this far away.
fn pixels_per_meter(distance: f32) -> f32 {
    return select(globals.seams.w / max(distance, 0.01), globals.seams.w, globals.depth.w == 0.0);
}

// How steeply a thing leaves a seam: 0 for level ground, 1 for a wall.
fn steepness(seam: vec3<f32>, place: vec3<f32>) -> f32 {
    return abs(place.y - seam.y) / max(distance(place, seam), 0.0001);
}

// How many pixels away from a seam steepness is measured at least.
const SEAM_PROBE: f32 = 5.0;

@fragment
fn fs_seams(in: SkyVaryings) -> @location(0) vec4<f32> {
    let pixel = in.clip.xy;
    let own = object_at(pixel);
    if own.z <= 0.0 {
        discard;
    }
    let size = vec2<f32>(textureDimensions(object_map));
    let here = scene_place(pixel / size);
    let scale = pixels_per_meter(here.distance);
    // Right in front of the camera a seam would fill the screen.
    let reach = min(globals.seams.x * scale, size.y * 0.07);
    if reach < 1.5 {
        discard;
    }
    let meters = reach / scale;
    // An uneven rim, fixed in the world, hides that there is a line at all.
    let place = here.world / globals.seams.x;
    let rough = noise(place.xz * 0.9 + place.y * vec2<f32>(0.7, 0.5)) * 0.6
        + noise(place.xz * 2.7 - place.y * vec2<f32>(1.9, 2.3)) * 0.4;
    let limit = meters * mix(0.55, 1.0, rough);

    let directions = i32(globals.seams.y);
    // Steps shorter than two pixels find nothing new.
    let steps = i32(clamp(ceil(reach * 0.5), 1.0, globals.seams.z));
    var color = vec3<f32>(0.0);
    var weight = 0.0;
    var shares = 0.0;
    var lean = 0.0;
    var measured = 0.0;
    var closest = 100.0;
    var closest_way = vec2<f32>(0.0);
    for (var k = 0; k < directions; k++) {
        let angle = (f32(k) + 0.5) / f32(directions) * 6.2832;
        let way = vec2<f32>(cos(angle), sin(angle));
        var near = 0.0;
        var far = -1.0;
        for (var s = 1; s <= steps; s++) {
            // Short steps first: what is near counts most, and must not be
            // stepped over.
            let along = reach * pow(f32(s) / f32(steps), 1.6);
            let at = pixel + way * along;
            if any(at < vec2<f32>(0.0)) || any(at >= size) {
                break;
            }
            let there = object_at(at).xy;
            if is_other(own.xy, there) {
                far = along;
                break;
            }
            // Blades in front of either side are looked past.
            if all(there == own.xy) {
                near = along;
            }
        }
        if far < 0.0 {
            continue;
        }
        // Halve the last step until the seam is known to a pixel.
        for (var s = 0; s < 5; s++) {
            if far - near < 0.4 {
                break;
            }
            let middle = (near + far) * 0.5;
            let there = object_at(pixel + way * middle).xy;
            if all(there == own.xy) {
                near = middle;
            } else if is_other(own.xy, there) {
                far = middle;
            } else {
                break;
            }
        }
        let other = object_at(pixel + way * far);
        let inside = scene_place((pixel + way * near) / size);
        let outside = scene_place((pixel + way * far) / size);
        // Only where they touch. Something far behind has no seam with this.
        let slack = meters * 0.4 + 5.0 / scale;
        let touching = 1.0 - smoothstep(slack, slack * 2.0, distance(inside.world, outside.world));
        let apart = distance(here.world, outside.world);
        let share = (1.0 - smoothstep(0.0, limit, apart)) * touching * other.z;
        if share <= 0.0 {
            continue;
        }
        // The mirror image, or something nearer to the seam where a blade or
        // another thing is in the way.
        var source = vec2<f32>(-1.0);
        for (var s = 0; s < 4; s++) {
            let at = pixel + way * mix(max(far * 2.0, far + 1.5), far + 0.5, f32(s) / 3.0);
            if all(object_at(at).xy == other.xy) {
                source = at;
                break;
            }
        }
        if source.x < 0.0 {
            continue;
        }
        let w = share * share * share;
        // How the two sides leave the seam, measured equally far from it.
        // Narrow things only have room for the shorter try.
        for (var s = 0; s < 2; s++) {
            let probe = max(far, SEAM_PROBE) / f32(1 + s);
            let mine = pixel + way * (far - probe);
            let theirs = pixel + way * (far + probe);
            if all(object_at(mine).xy == own.xy) && all(object_at(theirs).xy == other.xy) {
                let seam = (inside.world + outside.world) * 0.5;
                measured += w;
                lean += w * (steepness(seam, scene_place(mine / size).world)
                    - steepness(seam, scene_place(theirs / size).world));
                break;
            }
        }
        color += textureSampleLevel(scene_color, depth_sampler, source / size, 0.0).rgb * w;
        weight += w;
        shares += share * w;
        if far < closest {
            closest = far;
            closest_way = way;
        }
    }
    if weight <= 0.0 {
        discard;
    }
    // Far away it would only flicker.
    let visible = smoothstep(1.5, 4.0, reach);
    let most = 0.5 + 0.4 * clamp(lean / max(measured, 0.0001), -1.0, 1.0);
    // An average is calmer than the strongest share, which can change from
    // one pixel to the next.
    let shown = shares / weight * own.z * visible;
    let there = color / weight;
    if closest < 1.5 {
        // Right at the seam a pixel shows a bit of both already, which would
        // stay behind as a thin line. It gets its own color from further in.
        let further = pixel - closest_way * 1.5;
        if all(object_at(further).xy == own.xy) {
            let clean = textureSampleLevel(scene_color, depth_sampler, further / size, 0.0).rgb;
            return vec4<f32>(mix(clean, there, most), shown);
        }
    }
    return vec4<f32>(there, most * shown);
}

// -------------------------------------------------------------------- sky

struct SkyVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyVaryings {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: SkyVaryings;
    out.clip = vec4<f32>(p, 1.0, 1.0);
    out.ndc = p;
    return out;
}

@fragment
fn fs_sky(in: SkyVaryings) -> @location(0) vec4<f32> {
    let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - globals.camera.xyz);
    if lens_depth(direction) > 0.0 {
        return vec4<f32>(finish(water_haze(direction), globals.camera.xyz + direction * 10000.0), 1.0);
    }
    // Passing the camera position means no fog.
    let color = finish(full_sky(direction), globals.camera.xyz);
    // A little noise, or dark skies would show steps from one tone to the next.
    let grain = textureLoad(noise_map, vec2<i32>(in.clip.xy) & vec2<i32>(255), 0).x - 0.5;
    return vec4<f32>(color + grain / 255.0, 1.0);
}

// ------------------------------------------------------------------ lines

struct LineVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world: vec3<f32>,
};

@vertex
fn vs_line(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> LineVaryings {
    var out: LineVaryings;
    out.clip = globals.view_proj * vec4<f32>(position, 1.0);
    out.color = color;
    out.world = position;
    return out;
}

@fragment
fn fs_line(in: LineVaryings) -> @location(0) vec4<f32> {
    let fog = select(0.0, fog_share(distance(in.world, globals.camera.xyz)), globals.fog.x > 0.5);
    return vec4<f32>(encode_target(mix(in.color.rgb, globals.horizon.rgb, fog)), in.color.a);
}

// ---------------------------------------------------------- low-poly style

fn low_poly() -> bool {
    return globals.look_grain.z > 0.5;
}

// The way a whole triangle faces, on the same side as its smooth normal.
fn facet(world: vec3<f32>, smooth_n: vec3<f32>) -> vec3<f32> {
    let across = cross(dpdx(world), dpdy(world));
    let size = length(across);
    if size < 1e-12 {
        return smooth_n;
    }
    return across / size * select(-1.0, 1.0, dot(across, smooth_n) >= 0.0);
}

// -------------------------------------------------------------------- lit

fn mesh_varyings(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> Varyings {
    var out: Varyings;
    let world = swayed((m * vec4<f32>(v.position, 1.0)).xyz, i.m3.xyz);
    var seen = world;
    if material.emissive.w < 0.0 {
        // Lies on ground whose triangles get fewer from afar, see
        // Material::over_ground. Closer to the eye it looks the same.
        let away = distance(globals.camera.xyz, world);
        seen = mix(world, globals.camera.xyz, 0.02 * smoothstep(4.0, 60.0, away));
    }
    out.clip = globals.view_proj * vec4<f32>(seen, 1.0);
    out.world = world;
    out.normal = world_normal(m, unfold(v.normal));
    out.uv = shown_uv(v.uv);
    out.spot = out.uv;
    out.color = i.color * v.color;
    out.origin = i.m3.xyz;
    return out;
}

@vertex
fn vs_mesh(v: VertexIn, i: InstanceIn) -> Varyings {
    return mesh_varyings(v, i, model_matrix(i));
}

@vertex
fn vs_mesh_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> Varyings {
    return mesh_varyings(v, i, skin_matrix(i, b));
}

// The direction that a normal map holds. Compressed ones have no blue: it
// follows from the other two, as a direction is always one long.
fn read_bump(stored: vec3<f32>) -> vec3<f32> {
    let way = stored * 2.0 - 1.0;
    let up = sqrt(max(1.0 - dot(way.xy, way.xy), 0.0));
    return vec3<f32>(way.xy, select(way.z, up, stored.z == 0.0));
}

// Turns a normal by a direction from a normal map. How the image lies on the
// surface comes from neighboring pixels, so meshes need no tangents.
// After "Followup: Normal Mapping Without Precomputed Tangents" by Christian Schüler.
fn bend_normal(n: vec3<f32>, world: vec3<f32>, uv: vec2<f32>, bump: vec3<f32>) -> vec3<f32> {
    let world_x = dpdx(world);
    let world_y = dpdy(world);
    let uv_x = dpdx(uv);
    let uv_y = dpdy(uv);
    let a = cross(world_y, n);
    let b = cross(n, world_x);
    // Depends on whether the picture's rows go up or down.
    let turn = select(1.0, -1.0, dot(world_x, a) < 0.0);
    let right = (a * uv_x.x + b * uv_y.x) * turn;
    let down = (a * uv_x.y + b * uv_y.y) * turn;
    let size = max(dot(right, right), dot(down, down));
    if size <= 0.0 {
        return n;
    }
    return normalize((right * bump.x - down * bump.y) * inverseSqrt(size) + n * bump.z);
}

// Goes along the view into the height map of a material: how far the image
// moves, and how much sun gets there.
fn height_map_hit(uv: vec2<f32>, spot: vec2<f32>, world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let world_x = dpdx(world);
    let world_y = dpdy(world);
    let spot_x = dpdx(spot);
    let spot_y = dpdy(spot);
    let pixel_x = dpdx(uv);
    let pixel_y = dpdy(uv);
    let a = cross(world_y, n);
    let b = cross(n, world_x);
    let area = dot(world_x, a);
    let away = distance(globals.camera.xyz, world);
    let depth = material.extra.y * globals.relief.w
        * (1.0 - smoothstep(globals.relief.z * 0.5, globals.relief.z, away));
    let steps = i32(globals.relief.x);
    if steps == 0 || depth <= 0.0001 || abs(area) < 1e-12 {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    // How the image moves on the way through the whole depth.
    let view = view_direction(world);
    let down = max(-dot(view, n), 0.2);
    let way = (spot_x * dot(view, a) + spot_y * dot(view, b)) / area * depth / down;
    var before = 0.0;
    var above = 1.0 - textureSampleGrad(height_texture, color_sampler, uv, pixel_x, pixel_y).r;
    var hit = 0.0;
    for (var i = 1; i <= steps && above > 0.0; i++) {
        let t = f32(i) / f32(steps);
        let left = 1.0 - t - textureSampleGrad(height_texture, color_sampler, uv + way * t, pixel_x, pixel_y).r;
        hit = t;
        if left <= 0.0 {
            hit = mix(before, t, above / max(above - left, 0.0001));
            break;
        }
        above = left;
        before = t;
    }
    let moved = way * hit;
    // And from there towards the sun.
    let up = dot(globals.sun_direction.xyz, n);
    let sun_steps = i32(globals.relief.y);
    var covered = 0.0;
    if sun_steps > 0 && up > 0.05 {
        let sun = globals.sun_direction.xyz;
        let sun_way = (spot_x * dot(sun, a) + spot_y * dot(sun, b)) / area * depth / max(up, 0.25);
        let height = 1.0 - hit;
        for (var i = 1; i <= sun_steps; i++) {
            let level = hit * f32(i) / f32(sun_steps);
            let there = textureSampleGrad(height_texture, color_sampler, uv + moved + sun_way * level, pixel_x, pixel_y).r;
            covered = max(covered, (there - height - level) * 5.0);
        }
    }
    return vec3<f32>(moved, 1.0 - clamp(covered, 0.0, 1.0) * 0.85);
}

// The direction of a normal map, from a height map for materials without one.
fn bump_from_height(uv: vec2<f32>, spot_meters: f32, pixel_x: vec2<f32>, pixel_y: vec2<f32>) -> vec3<f32> {
    let e = max(1.0 / vec2<f32>(textureDimensions(height_texture)), vec2<f32>(max(length(pixel_x), length(pixel_y))));
    let right = textureSampleGrad(height_texture, color_sampler, uv + vec2<f32>(e.x, 0.0), pixel_x, pixel_y).r
        - textureSampleGrad(height_texture, color_sampler, uv - vec2<f32>(e.x, 0.0), pixel_x, pixel_y).r;
    let down = textureSampleGrad(height_texture, color_sampler, uv + vec2<f32>(0.0, e.y), pixel_x, pixel_y).r
        - textureSampleGrad(height_texture, color_sampler, uv - vec2<f32>(0.0, e.y), pixel_x, pixel_y).r;
    let steep = vec2<f32>(right, -down) / (2.0 * e) * material.extra.y / max(spot_meters, 0.0001);
    return normalize(vec3<f32>(-steep, 1.0));
}

// Everything in one plain gray, lit from where the camera is, a little from
// above and from the left. It shows shapes without their materials.
@fragment
fn fs_solid(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = normalize(in.normal) * select(-1.0, 1.0, front);
    let to_eye = normalize(globals.camera.xyz - in.world);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye) + vec3<f32>(0.0001, 0.0, 0.0));
    let lamp = normalize(to_eye + vec3<f32>(0.0, 0.55, 0.0) - side * 0.35);
    // Leaves and blades are thin and seen from both sides, so the far side
    // gets most of the light too instead of going black.
    let facing = dot(n, lamp);
    let shade = 0.28 + 0.72 * max(facing, -0.7 * facing);
    return vec4<f32>(vec3<f32>(0.46) * shade, 1.0);
}

// The edges of the triangles. Every object has a color of its own, made
// from where it stands, so that neighbours can be told apart.
@fragment
fn fs_wire(in: Varyings) -> @location(0) vec4<f32> {
    let seed = fract(sin(dot(in.origin, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
    let hue = 0.5 + 0.5 * cos(6.28318 * (seed + vec3<f32>(0.0, 0.33, 0.67)));
    return vec4<f32>(mix(hue, vec3<f32>(1.0), 0.2), 1.0);
}

// What a material and its images say about a place, before any light.
struct LitSurface {
    base: vec4<f32>,
    // The surface with its bumps, and without them.
    n: vec3<f32>,
    geometric: vec3<f32>,
    metallic: f32,
    roughness: f32,
    // How open the place is.
    shading: f32,
    glow: vec3<f32>,
};

fn lit_surface(in: Varyings, front: bool) -> LitSurface {
    var out: LitSurface;
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    // How the images move from pixel to pixel, before anything jumps.
    let pixel_x = dpdx(in.uv);
    let pixel_y = dpdy(in.uv);
    let meters = max(length(dpdx(in.world)), length(dpdy(in.world)))
        / max(max(length(dpdx(in.spot)), length(dpdy(in.spot))), 1e-9);
    var uv = in.uv;
    let has_height = material.extra.z > 0.5 && !low_poly();
    if has_height {
        let hit = height_map_hit(in.uv, in.spot, in.world, geometric);
        uv += hit.xy;
        bump_sun = hit.z;
    }
    out.base = textureSampleGrad(color_texture, color_sampler, uv, pixel_x, pixel_y) * material.color * in.color;
    var bump = read_bump(textureSampleGrad(normal_texture, color_sampler, uv, pixel_x, pixel_y).xyz);
    let surface = textureSampleGrad(surface_texture, color_sampler, uv, pixel_x, pixel_y).rgb;
    out.glow = textureSampleGrad(emissive_texture, color_sampler, uv, pixel_x, pixel_y).rgb * material.emissive.rgb;
    if has_height && material.extra.w < 0.5 {
        bump = bump_from_height(uv, meters, pixel_x, pixel_y);
    }
    let bumpiness = select(material.params.z, 1.0, has_height && material.extra.w < 0.5);
    let bent = bend_normal(
        geometric, in.world, in.uv, vec3<f32>(bump.xy * bumpiness, max(bump.z, 0.01)));
    out.n = select(bent, geometric, low_poly());
    out.geometric = geometric;
    out.shading = mix(1.0, surface.r, material.params.w);
    out.metallic = material.params.x * surface.b;
    out.roughness = material.params.y * surface.g;
    return out;
}

// Lights a surface, for the picture.
fn lit_picture(in: Varyings, s: LitSurface) -> vec4<f32> {
    let edge = max(fwidth(s.base.a), 0.0001);
    var alpha = select(1.0, s.base.a, material.options.z > 0.5);
    if material.options.x > 0.0 {
        alpha = clamp((s.base.a - material.options.x) / edge + 0.5, 0.0, 1.0);
        if alpha <= 0.0 {
            discard;
        }
    }
    if material.slant.z > 0.5 {
        alpha *= cut_share(in.world);
        if alpha <= 0.0 {
            discard;
        }
    }
    if material.options.y > 0.5 {
        let plain = clamp(s.base.rgb + s.glow, vec3<f32>(0.0), vec3<f32>(1.0));
        // It shines as bright as white paper, whatever its color would mean as
        // light, see fs_bloom_bright.
        let solid = material.options.x <= 0.0 && material.options.z < 0.5 && material.slant.z < 0.5;
        // The fog of the engine leaves it alone, other kinds do not.
        let fog = select(0.0, fog_share(distance(in.world, globals.camera.xyz)), globals.fog.x > 0.5);
        let shown = mix(plain, globals.horizon.rgb, fog);
        return vec4<f32>(encode_target(shown), select(alpha, 0.0, solid && keeps_light()));
    }
    let openness = s.shading * openness_at(in.clip.xy);
    let color = shade(in.world, s.n, s.geometric, s.base.rgb, s.metallic, s.roughness, openness) + s.glow;
    let shown = with_mirror_image(finish(color, in.world), in.world, s, openness);
    return vec4<f32>(shown, alpha);
}

// Smooth surfaces mirror what is on the screen.
fn with_mirror_image(before: vec3<f32>, world: vec3<f32>, s: LitSurface, openness: f32) -> vec3<f32> {
    let smoothness = 1.0 - smoothstep(0.05, MIRROR_ROUGHEST, s.roughness);
    if !mirrors() || smoothness <= 0.0 {
        return before;
    }
    let v = normalize(globals.camera.xyz - world);
    let f0 = mix(vec3<f32>(0.04), s.base.rgb, s.metallic);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(s.n, v), 0.0), 5.0);
    let image = mirror_image(world, s.n, s.roughness / MIRROR_ROUGHEST);
    let amount = clamp(fresnel + material.extra.x, vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(before, image.rgb, amount * smoothness * image.a * openness);
}

@fragment
fn fs_lit(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return lit_picture(in, lit_surface(in, front));
}

// Stands in for a material whose own shader has a mistake: squares that nobody
// takes for a real surface.
@fragment
fn fs_broken(in: Varyings) -> @location(0) vec4<f32> {
    let square = vec2<i32>(in.clip.xy / 12.0);
    let color = select(vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(0.0), ((square.x + square.y) & 1) == 0);
    return vec4<f32>(encode_target(color), select(1.0, 0.0, keeps_light()));
}

// ------------------------------------------------------------------- toon

// The full light on a flat side, the same all around a thing.
fn toon_light() -> vec3<f32> {
    let around = globals.sky.rgb * 0.4 + globals.horizon.rgb * 0.45;
    let own = (globals.light_above.rgb + globals.light_below.rgb) * 0.5;
    return globals.sun_color.rgb * 0.37 + select(around * globals.counts.y, own, globals.fog.w > 0.5);
}

// Turns a smooth change from 0 to 1 into steps. `middle` is where the middle
// one lies.
fn toon_steps(x: f32, middle: f32) -> f32 {
    let edges = clamp(i32(material.params.x + 0.5) - 1, 1, 5);
    let gap = 0.42 / f32(edges);
    // One pixel wide at least, so that crisp steps have smooth stairs.
    let soft = max(fwidth(x) * 0.7, material.params.y * mix(0.4, gap * 0.5, f32(edges - 1) / 4.0));
    var sum = 0.0;
    for (var k = 0; k < edges; k++) {
        let edge = middle + (f32(k) - f32(edges - 1) * 0.5) * gap;
        sum += smoothstep(edge - soft, edge + soft, x);
    }
    return sum / f32(edges);
}

// How much of the shade's pattern covers a pixel, for a shade from 0 to 1. It
// stays the same size on the screen and follows the thing.
fn toon_pattern(world: vec3<f32>, origin: vec3<f32>, shade: f32) -> f32 {
    let here = globals.view_proj * vec4<f32>(world, 1.0);
    let place = here.xy / here.w;
    let pixel = vec2<f32>(dpdx(place.x), dpdy(place.y));
    let foot = globals.view_proj * vec4<f32>(origin, 1.0);
    let from_foot = select(place, place - foot.xy / max(foot.w, 0.01), foot.w > 0.01);
    // In pixels of a picture that is 1080 high.
    let fine = 540.0 * abs(pixel.y);
    let p = from_foot / select(vec2<f32>(1.0), pixel, abs(pixel) > vec2<f32>(1e-9)) * fine;
    let cell = 11.0 * max(material.extra.z, 0.2);
    let q = vec2<f32>(p.x + p.y, p.y - p.x) * 0.70711 / cell;
    let blur = 0.75 * fine / cell;
    if material.extra.y < 1.5 {
        let away = length(fract(q) - 0.5);
        let reach = sqrt(shade) * 0.74;
        return smoothstep(reach + blur, reach - blur, away) * step(0.02, shade);
    }
    let lines = abs(fract(q) - 0.5);
    let crossed = material.extra.y > 2.5;
    let first = select(shade, min(shade * 1.4, 1.0) * 0.6, crossed) * 0.5;
    var ink = smoothstep(first + blur, first - blur, lines.x) * step(0.02, shade);
    if crossed {
        let second = max(shade - 0.45, 0.0) * 0.6;
        ink = max(ink, smoothstep(second + blur, second - blur, lines.y) * step(0.02, second));
    }
    return ink;
}

fn toon_surface(in: Varyings, front: bool) -> LitSurface {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let geometric = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    let bump = read_bump(textureSample(normal_texture, color_sampler, in.uv).xyz);
    let glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;
    let bent = bend_normal(geometric, in.world, in.uv, vec3<f32>(bump.xy, max(bump.z, 0.01)));
    let n = select(bent, geometric, low_poly());
    return LitSurface(base, n, geometric, 0.0, 1.0, 1.0, glow);
}

@fragment
fn fs_toon(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return toon_picture(in, front, toon_surface(in, front));
}

fn lamp_most(lamp: PointLight) -> f32 {
    return max(max(lamp.color.r, lamp.color.g), max(lamp.color.b, 0.001));
}

// How bright a lamp is at a place that lies this far from it, 0 to 4.
fn toon_level(lamp: PointLight, offset: vec3<f32>) -> f32 {
    let distance2 = max(dot(offset, offset), 0.01);
    let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
    let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
    let bright = lamp_most(lamp) * window * window * lamp_cone(lamp, offset) / distance2 * 0.31;
    return bright / (bright + 0.6) * 4.0;
}

// Lights a surface like a drawing.
fn toon_picture(in: Varyings, front: bool, s: LitSurface) -> vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let base = s.base;
    let n = s.n;
    let v = normalize(globals.camera.xyz - in.world);
    let l = globals.sun_direction.xyz;

    // From 0 for sides that turn away from the sun to 1 for those that face it.
    let facing = dot(n, l) * 0.5 + 0.5;
    // Shadows of other things, as dark as asked for, with an edge as crisp as
    // that of the thing's own shade.
    let strength = globals.sun_direction.w * globals.shadows.z;
    let open = 1.0 - (1.0 - shadow_on(in.world + l * 0.08, s.geometric)) / max(strength, 0.001);
    let fuzzy = max(fwidth(open) * 0.7, 0.06 + 0.44 * material.params.y);
    // Sides that turn away have their own steps. The shadow that a thing throws
    // on itself there would fray them.
    let turned_to = smoothstep(-0.10, 0.03, dot(smooth_n, l));
    let sunny = mix(1.0, smoothstep(0.5 - fuzzy, 0.5 + fuzzy, open), strength * turned_to);

    let middle = clamp(material.extra.x, 0.0, 1.0);
    var lit = toon_steps(facing, middle) * sunny;
    if material.extra.y > 0.5 {
        let own = smoothstep(middle + 0.22, middle - 0.36, facing);
        lit = 1.0 - toon_pattern(in.world, in.origin, max(own, (1.0 - sunny) * 0.62));
    }
    let light = toon_light();
    let tint = material.color2.rgb;
    var color = base.rgb * mix(tint, vec3<f32>(1.0), lit) * light;
    // Corners get a hint of the shade's color.
    color *= mix(mix(vec3<f32>(1.0), tint, 0.45), vec3<f32>(1.0), s.shading * openness_at(in.clip.xy));

    // Lamps throw pools of light with steps of their own.
    let across = dpdx(in.world);
    let down = dpdy(in.world);
    var near = lamps_near(in.world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let lamp = lamps.each[i];
        let offset = lamp.position_range.xyz - in.world;
        let turned = smoothstep(-0.02, 0.04 + material.params.y * 0.6, dot(n, normalize(offset)));
        // Three steps, wherever the lamp is as bright as they are.
        let level = toon_level(lamp, offset);
        // How much it changes to the next pixel. Browsers do not allow fwidth
        // here, as neighbours can look at other lamps.
        let change = abs(toon_level(lamp, offset - across) - level)
            + abs(toon_level(lamp, offset - down) - level);
        let blur = clamp(max(change, material.params.y), 0.02, 1.0);
        let stepped = floor(level) + smoothstep(1.0 - blur, 1.0, fract(level));
        let share = min(stepped / 4.0, 0.85);
        color += base.rgb * lamp.color.rgb / lamp_most(lamp) * turned * 0.6 * share / (1.0 - share);
    }

    // The highlight is a patch with an edge.
    let size = material.params.z;
    if size > 0.0 {
        let shine = dot(n, normalize(v + l));
        let limit = 1.0 - size * size * 0.12;
        let blur = max(fwidth(shine) * 0.7, material.params.y * 0.03);
        let amount = smoothstep(limit - blur, limit + blur, shine) * sunny * step(0.0, dot(n, l));
        color = mix(color, mix(base.rgb, vec3<f32>(1.0), 0.8) * light * 1.25, amount * 0.85);
    }
    // So is the light around the rim, mostly on the side of the sun.
    let rim = material.params.w;
    if rim > 0.0 {
        let grazing = 1.0 - max(dot(n, v), 0.0);
        let limit = 1.0 - rim * 0.55 * smoothstep(0.15, 0.85, facing);
        let blur = max(fwidth(grazing) * 0.7, 0.01 + material.params.y * 0.2);
        let amount = smoothstep(limit - blur, limit + blur, grazing) * mix(0.35, 1.0, sunny);
        color += mix(base.rgb, vec3<f32>(1.0), 0.35) * light * amount * 0.45;
    }

    var alpha = select(1.0, base.a, material.options.z > 0.5);
    if material.options.x > 0.0 {
        alpha = clamp((base.a - material.options.x) / max(fwidth(base.a), 0.0001) + 0.5, 0.0, 1.0);
        if alpha <= 0.0 {
            discard;
        }
    }
    if material.slant.z > 0.5 {
        alpha *= cut_share(in.world);
        if alpha <= 0.0 {
            discard;
        }
    }
    return vec4<f32>(finish(color + s.glow, in.world), alpha);
}

struct OutlineVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

// The far side of the thing, moved out until it shows around the near side.
fn outline_varyings(v: VertexIn, m: mat4x4<f32>) -> OutlineVaryings {
    var out: OutlineVaryings;
    var world = (m * vec4<f32>(v.position, 1.0)).xyz;
    let away = (globals.view_proj * vec4<f32>(world, 1.0)).w;
    // How large something one meter high is at a distance of one meter.
    let zoom = length(vec3<f32>(
        globals.view_proj[0].y, globals.view_proj[1].y, globals.view_proj[2].y));
    // Thinner far away, or small things would be all line.
    let width = material.outline.w * min(1.0, 14.0 / max(away, 0.001));
    world += world_normal(m, unfold(v.normal)) * v.uv.x * width * max(away, 0.0) / (540.0 * zoom);
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    return out;
}

@vertex
fn vs_outline(v: VertexIn, i: InstanceIn) -> OutlineVaryings {
    return outline_varyings(v, model_matrix(i));
}

@vertex
fn vs_outline_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> OutlineVaryings {
    return outline_varyings(v, skin_matrix(i, b));
}

@fragment
fn fs_outline(in: OutlineVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(finish(material.outline.rgb * toon_light(), in.world), 1.0);
}

// ------------------------------------------------------------------ water

// How much of a pattern can still be drawn when this many of its waves fall into
// one pixel. Half a wave is the finest a screen can show. Finer ones would
// turn into stripes and sparkles.
fn drawable(waves_per_pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.2, 0.5, waves_per_pixel);
}

// Height and slope of the surface: x = height, yz = d/dx and d/dz. Waves that
// are finer than `pixel`, the size of a pixel in units of `p`, are left out. w is
// how much of the slope is left.
fn waves(p: vec2<f32>, t: f32, pixel: f32) -> vec4<f32> {
    var directions = array<vec2<f32>, 5>(
        vec2<f32>(0.80, 0.60), vec2<f32>(-0.45, 0.89), vec2<f32>(0.98, -0.20),
        vec2<f32>(0.24, -0.97), vec2<f32>(-0.83, -0.56));
    var sum = vec3<f32>(0.0);
    var kept = 0.0;
    var total = 0.0;
    var frequency = 0.55;
    var amplitude = 0.5;
    for (var i = 0; i < 5; i++) {
        let d = directions[i];
        // Longer waves travel faster, as they do in deep water.
        let phase = dot(d, p) * frequency + t * sqrt(9.8 * frequency) * 0.5;
        let part = drawable(pixel * frequency / 6.2831853);
        sum += vec3<f32>(sin(phase), d * cos(phase) * frequency) * amplitude * part;
        kept += amplitude * frequency * part;
        total += amplitude * frequency;
        frequency *= 1.83;
        amplitude *= 0.52;
    }
    return vec4<f32>(sum, kept / total);
}

@vertex
fn vs_water(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    var world = (model_matrix(i) * vec4<f32>(v.position, 1.0)).xyz;
    let size = max(material.params.z, 0.01);
    // Far away the surface is flat, or its crests would flicker over each other.
    let wave = waves(world.xz / size, globals.camera.w * material.params.y, 0.0).xyz
        * (1.0 - smoothstep(60.0, 180.0, distance(world, globals.camera.xyz)));
    // Crest height, used for foam.
    out.uv = vec2<f32>(wave.x, 0.0);
    world.y += wave.x * material.params.x;
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    out.color = i.color;
    out.origin = i.m3.xyz;
    return out;
}

// Rings that spread from everything that stands in the water: x and y are the
// slope they add, z is foam right around the thing.
fn rings(world: vec3<f32>, t: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < i32(globals.counts.z); k++) {
        let presence = globals.presences[k];
        let radius = presence.w;
        // Only things that reach through the surface.
        if abs(presence.y - world.y) > radius + 0.6 {
            continue;
        }
        let offset = world.xz - presence.xz;
        let distance = length(offset);
        let reach = radius * 5.0;
        if distance > reach || distance < 0.0001 {
            continue;
        }
        let fade = (1.0 - distance / reach) * (1.0 - distance / reach);
        let ring = cos(distance * 9.0 - t * 5.0);
        sum += vec3<f32>(offset / distance * ring * fade * 0.22,
            (1.0 - smoothstep(radius * 0.7, radius * 1.25, distance)) * 0.8
            + smoothstep(0.86, 1.0, ring) * fade * 0.5);
    }
    return sum;
}

// What lies behind the water at a pixel: its place in the picture, and its
// distance. Where a blade of grass in front covers part of the pixel, the
// stored depth is that of the blade. The water next to it knows better, so the
// nearest places around are asked. `z` is negative when none of them does.
fn behind_water(pixel: vec2<f32>, surface: f32) -> vec3<f32> {
    let here = scene_distance(pixel);
    // Waves reach a little below the ground at the shore, which is no blade.
    if here > surface - 0.05 {
        return vec3<f32>(pixel, here);
    }
    for (var ring = 1; ring <= 3; ring++) {
        var best = vec3<f32>(pixel, -1.0);
        for (var side = 0; side < 8; side++) {
            let angle = f32(side) * 0.785398;
            let at = pixel + round(vec2<f32>(cos(angle), sin(angle)) * f32(ring));
            let distance = scene_distance(at);
            if distance > surface - 0.05 && distance > best.z {
                best = vec3<f32>(at, distance);
            }
        }
        if best.z > 0.0 {
            return best;
        }
    }
    return vec3<f32>(pixel, -1.0);
}

@fragment
fn fs_water(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let t = globals.camera.w * material.params.y;
    let size = max(material.params.z, 0.01);
    let p = in.world.xz / size;
    let to_camera = globals.camera.xyz - in.world;
    let v = normalize(to_camera);
    // The underside of the surface is what one sees from below, whatever the
    // waves do.
    let from_below = !front;

    // Fine ripples fade out with distance so they do not shimmer.
    let plain = low_poly();
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    // The noise of the ripples has three layers, the finest 4.3 times as fine.
    let detail = select(drawable(pixel * 2.6 * 2.1) / (1.0 + length(to_camera) * 0.05), 0.0, plain);
    let wave = waves(p, t, pixel);
    let calm = 1.0 - wave.w;
    let flat_n = facet(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let e = 0.08;
    let ripple_p = p * 2.6 + vec2<f32>(t * 0.45, t * 0.3);
    let detailed = globals.detail.x > 0.5;
    var ripple = vec2<f32>(0.0);
    if detailed && detail > 0.0 {
        let r0 = fbm(ripple_p);
        ripple = vec2<f32>(
            fbm(ripple_p + vec2<f32>(e, 0.0)) - r0,
            fbm(ripple_p + vec2<f32>(0.0, e)) - r0) / e;
    }
    let ring = rings(in.world, t) * material.extra.w;
    let slope = wave.yz * material.params.x / size + ripple * 0.10 * detail + ring.xy;
    // Low waves would hardly show their facets, so those lean more than they do.
    let n = select(normalize(vec3<f32>(-slope.x, 1.0, -slope.y)),
        normalize(flat_n * vec3<f32>(3.0, 1.0, 3.0)), plain);

    let sun = globals.sun_direction.xyz;
    let lit = shadow(in.world, n);
    let daylight = water_light() * mix(0.45, 1.0, lit);

    if from_below {
        // Straight up one sees the sky through a round window. Further out the
        // surface is a mirror that shows the water below.
        let down = -n;
        let bent = refract(-v, down, 1.33);
        let mirror = dot(bent, bent) < 0.0001;
        let window = smoothstep(0.62, 0.78, dot(v, down));
        let above = sky_color(normalize(select(bent, vec3<f32>(0.0, 1.0, 0.0), mirror))) * 0.9
            + globals.sun_color.rgb * pow(max(dot(bent, sun), 0.0), 60.0) * 0.6;
        let below = water_haze(reflect(-v, down)) * 0.8;
        let seen = mix(below, above, window * f32(!mirror));
        return vec4<f32>(finish(seen, in.world), 0.92);
    }

    let nv = max(dot(n, v), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);

    // How much water lies between the surface and the ground behind it.
    let surface = view_depth(in.clip.z);
    let behind = behind_water(in.clip.xy, surface);
    // Between two blades there may be no water around to ask. It is deep then,
    // which draws no foam.
    let thickness = select(max(behind.z - surface, 0.0), max(material.extra.x, 0.0) * 4.0 + 1.0,
        behind.z < 0.0);
    // Waves bend the view of what lies below, more where the water is deeper.
    let size_px = vec2<f32>(textureDimensions(scene_color));
    var below_px = behind.xy + n.xz * vec2<f32>(1.0, -1.0) * size_px.y * 0.06
        * clamp(thickness, 0.0, 1.5) / (1.0 + surface * 0.15);
    below_px = clamp(below_px, vec2<f32>(0.5), size_px - 0.5);
    // Not when that would show something in front of the water.
    var seen_through = scene_distance(below_px) - surface;
    if seen_through <= 0.0 {
        below_px = behind.xy;
        seen_through = thickness;
    }
    let reach = max(material.extra.y, 0.05);
    // From afar water only mirrors the sky.
    let murk = mix(1.0 - exp(-seen_through / reach), 1.0,
        smoothstep(60.0, 200.0, length(to_camera)));

    // Looking straight down shows the deep color, and crests let light through.
    let crest = smoothstep(-0.4, 1.0, in.uv.x);
    let depth_mix = clamp(0.25 + crest * 0.45 + (1.0 - nv) * 0.3, 0.0, 1.0);
    var body = mix(material.color2.rgb, material.color.rgb, depth_mix);
    // Shallow water takes the bright color.
    body = mix(material.color.rgb * 1.25, body, smoothstep(0.0, 1.0, murk)) * in.color.rgb;
    body *= daylight;

    var reflection_direction = reflect(-v, n);
    reflection_direction.y = abs(reflection_direction.y);
    var color = mix(body, sky_color(reflection_direction), fresnel);

    let h = normalize(v + sun);
    // Smoothed waves still scatter the sun, as a wide and weaker shine.
    color += globals.sun_color.rgb * pow(max(dot(n, h), 0.0), mix(420.0, 60.0, calm)) * mix(2.2, 0.35, calm) * lit;

    // Foam is a thin lace that only gathers on the highest crests.
    let foam_p = p * 1.9 - vec2<f32>(t * 0.12, t * 0.08);
    let foam_noise = fbm(foam_p * 1.6);
    var lace = 0.0;
    if detailed {
        lace = 1.0 - smoothstep(0.03, 0.22, cracks(foam_p * 1.7 + foam_noise * 1.3));
    }
    let gather = smoothstep(0.72, 1.15, crest * 0.8 + foam_noise * 0.5);
    let fine = drawable(pixel * 3.2);
    // Without the lace it would be a white smear.
    var foam = gather * mix(lace, 1.0, gather * 0.35) * material.params.w * fine
        * select(0.4, 1.0, detailed);

    // Along the shore: a solid edge, and lines that wander towards the land.
    let shore = max(material.extra.x, 0.0001);
    let near = thickness / shore + (foam_noise - 0.5) * 0.7;
    let edge = 1.0 - smoothstep(0.10, 0.32, near);
    let lines = smoothstep(0.55, 0.9, sin(near * 9.0 + t * 1.6 + foam_noise * 4.0))
        * (1.0 - smoothstep(0.3, 1.0, near)) * mix(0.35, 1.0, lace) * fine;
    foam += max(edge, lines) * step(0.0001, material.extra.x) * step(thickness, shore * 4.0);
    // The low-poly style has one clean band along the shore.
    foam = select(foam, 0.9 * step(thickness, shore * 0.35 * (1.0 + 0.3 * sin(t * 1.4)))
        * step(0.0001, material.extra.x), plain);
    // What the player holds would turn white in it.
    foam *= smoothstep(0.7, 1.6, surface);
    foam = clamp(foam + ring.z * mix(0.4, 1.0, lace), 0.0, 1.0);
    color = mix(color, vec3<f32>(0.92, 0.97, 1.0) * daylight * 1.3, foam);

    // Clear where it is shallow, so the ground shows through.
    let alpha = clamp(mix(mix(0.10, 0.94, murk), 1.0, fresnel) + foam, 0.0, 1.0);
    var shown = finish(color, in.world);
    if !mirrors() {
        return vec4<f32>(shown, alpha);
    }
    // The bent picture of what lies below, with the water over it, and the
    // mirror image of what stands around the water on top.
    let below = textureSampleLevel(scene_color, trail_sampler, below_px / size_px, 0.0).rgb;
    shown = mix(below, shown, alpha);
    // Calmer than the waves are, or the image would break into shreds.
    let mirror_n = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), n, 0.35));
    let image = mirror_image(in.world, mirror_n, 0.25);
    shown = mix(shown, image.rgb, fresnel * image.a * (1.0 - foam));
    return vec4<f32>(shown, 1.0);
}

// ----------------------------------------------------------- snow and ice

fn cell_point(cell: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash2(cell), hash2(cell + 57.3)) * 0.8 + 0.1;
}

// Distance to the nearest border between random cells, which looks like cracks.
fn cracks(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    var nearest = 8.0;
    var second = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2<f32>(f32(x), f32(y));
            let d = distance(p, c + cell_point(c));
            if d < nearest {
                second = nearest;
                nearest = d;
            } else if d < second {
                second = d;
            }
        }
    }
    return second - nearest;
}

// Flat coordinates for a surface facing in any direction.
fn surface_uv(world: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let a = abs(n);
    if a.y >= a.x && a.y >= a.z {
        return world.xz;
    }
    if a.x >= a.z {
        return world.zy;
    }
    return world.xy;
}

struct IcePattern {
    drift: f32,
    clouds: f32,
    surface_crack: f32,
    deep_crack: f32,
    bump: vec2<f32>,
};

fn ice_pattern(p: vec2<f32>, view: vec2<f32>, facing: f32) -> IcePattern {
    var out: IcePattern;
    let e = 0.06;
    let center = fbm(p * 2.4);
    // Looking at an angle shifts the deeper layer, which gives it depth.
    let deep = p - view / max(abs(facing), 0.35) * 0.10;
    out.drift = fbm(p * 1.3);
    out.clouds = 0.5;
    out.surface_crack = 1.0 - smoothstep(0.0, 0.035, cracks(p * 1.1 + fbm(p * 3.0) * 0.35));
    if globals.detail.y > 0.5 {
        out.clouds = fbm(deep * 1.7 + 5.0);
        out.bump = vec2<f32>(
            fbm((p + vec2<f32>(e, 0.0)) * 2.4) - center,
            fbm((p + vec2<f32>(0.0, e)) * 2.4) - center) / e;
    }
    if globals.detail.y > 1.5 {
        out.deep_crack = 1.0 - smoothstep(0.0, 0.10, cracks(deep * 2.1 + 9.0));
    }
    return out;
}

struct Trail {
    pressed: f32,
    piled: f32,
    // Added to the normal: towards the middle of a groove, away from a pile.
    slope: vec3<f32>,
};

// What moving things left in the snow at this place.
fn trail_at(world: vec3<f32>, n: vec3<f32>) -> Trail {
    var out: Trail;
    let area = globals.trails;
    let uv = (world.xz - area.xy) / area.z + 0.5;
    let inside = all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0));
    if area.w < 0.5 || !inside {
        return out;
    }
    // From afar single pixels would flicker, so trails fade out there.
    let near = 1.0 - smoothstep(35.0, 70.0, distance(globals.camera.xyz, world));
    // A smooth curve through the 16 pixels around, and its slope. Blending
    // only the nearest four shows every pixel as a step along a line.
    let size = vec2<i32>(textureDimensions(trail_map));
    let spot = uv * vec2<f32>(size) - 0.5;
    let first = floor(spot);
    let f = spot - first;
    let r = 1.0 - f;
    let weights = array<vec2<f32>, 4>(
        r * r * r / 6.0,
        (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0,
        (4.0 - 6.0 * r * r + 3.0 * r * r * r) / 6.0,
        f * f * f / 6.0);
    let slopes = array<vec2<f32>, 4>(
        -r * r * 0.5, (1.5 * f - 2.0) * f, (2.0 - 1.5 * r) * r, f * f * 0.5);
    var here = vec2<f32>(0.0);
    var along_x = vec2<f32>(0.0);
    var along_z = vec2<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let at = clamp(vec2<i32>(first) + vec2<i32>(x - 1, y - 1), vec2<i32>(0), size - 1);
            let value = textureLoad(trail_map, at, 0).rg;
            here += value * weights[x].x * weights[y].y;
            along_x += value * slopes[x].x * weights[y].y;
            along_z += value * weights[x].x * slopes[y].y;
        }
    }
    // For each pixel of a map with 1024 of them, which the strength is made for.
    let per_pixel = 2.0 * f32(size.x) / 1024.0;
    // Only on ground that faces up; walls keep no footprints.
    let flat = smoothstep(0.45, 0.8, n.y) * near;
    let height_x = (along_x.g - along_x.r) * per_pixel;
    let height_z = (along_z.g - along_z.r) * per_pixel;
    out.pressed = here.r * flat;
    out.piled = here.g * flat;
    out.slope = vec3<f32>(-height_x, 0.0, -height_z) * 1.6 * flat;
    return out;
}

@fragment
fn fs_snow_ice(in: Varyings) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let v = normalize(globals.camera.xyz - in.world);
    if low_poly() {
        // Every facet is either snow or ice, in one color. Trails still show.
        let trail = trail_at(in.world, geometric);
        let pressed = clamp(trail.pressed * material.extra.x, 0.0, 1.0);
        let is_snow = geometric.y > 1.0 - material.params.x;
        let white = material.color.rgb * mix(vec3<f32>(0.95, 0.98, 1.0), vec3<f32>(0.6, 0.7, 0.88), pressed);
        let ice = mix(material.color2.rgb, vec3<f32>(0.8, 0.93, 1.0), 0.2 + 0.3 * abs(geometric.x));
        let base = select(ice, white, is_snow) * in.color.rgb;
        let color = shade(in.world, geometric, geometric, base, 0.0,
            select(0.35, 0.9, is_snow), openness_at(in.clip.xy));
        return vec4<f32>(finish(color, in.world), 1.0);
    }
    let q = in.world * material.params.w;
    let p = surface_uv(q, geometric);

    // Blend the pattern from three sides, so curved shapes have no seams. Most
    // pixels face one way and only pay for a single side.
    var weights = pow(abs(geometric), vec3<f32>(6.0));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.03, vec3<f32>(0.0));
    weights /= weights.x + weights.y + weights.z;
    var drift = 0.0;
    var clouds = 0.0;
    var surface_crack = 0.0;
    var deep_crack = 0.0;
    var bump = vec3<f32>(0.0);
    if weights.x > 0.0 {
        let s = ice_pattern(q.zy, v.zy, geometric.x);
        drift += s.drift * weights.x;
        clouds += s.clouds * weights.x;
        surface_crack += s.surface_crack * weights.x;
        deep_crack += s.deep_crack * weights.x;
        bump += vec3<f32>(0.0, s.bump.y, s.bump.x) * weights.x;
    }
    if weights.y > 0.0 {
        let s = ice_pattern(q.xz, v.xz, geometric.y);
        drift += s.drift * weights.y;
        clouds += s.clouds * weights.y;
        surface_crack += s.surface_crack * weights.y;
        deep_crack += s.deep_crack * weights.y;
        bump += vec3<f32>(s.bump.x, 0.0, s.bump.y) * weights.y;
    }
    if weights.z > 0.0 {
        let s = ice_pattern(q.xy, v.xy, geometric.z);
        drift += s.drift * weights.z;
        clouds += s.clouds * weights.z;
        surface_crack += s.surface_crack * weights.z;
        deep_crack += s.deep_crack * weights.z;
        bump += vec3<f32>(s.bump, 0.0) * weights.z;
    }

    let facing_up = geometric.y + (drift - 0.5) * 0.55;
    let limit = 1.0 - material.params.x;
    let snow = smoothstep(limit - 0.07, limit + 0.07, facing_up);
    let open = openness_at(in.clip.xy);

    // Snow: soft bumps, bluish shade, and grains that glint as the view moves.
    let trail = trail_at(in.world, geometric);
    let snow_n = normalize(geometric - bump * 0.10 + trail.slope * material.extra.x);
    var snow_base = material.color.rgb * mix(vec3<f32>(0.80, 0.88, 1.0), vec3<f32>(1.0), drift);
    // Pressed snow is denser and darker, and piles catch more light.
    let pressed = trail.pressed * material.extra.x;
    snow_base *= mix(vec3<f32>(1.0), vec3<f32>(0.56, 0.66, 0.86), clamp(pressed, 0.0, 1.0));
    snow_base *= 1.0 + trail.piled * 0.12 * material.extra.x;
    var snow_color = shade(in.world, snow_n, geometric, snow_base, 0.0, 0.85,
        open * (1.0 - 0.45 * clamp(pressed, 0.0, 1.0)));

    let grain_cell = floor(p * 70.0);
    let grain = hash2(grain_cell);
    let tilt = vec3<f32>(
        hash2(grain_cell + 11.0), hash2(grain_cell + 23.0), hash2(grain_cell + 37.0)) - 0.5;
    let grain_n = normalize(geometric + tilt * 1.4);
    let glint = pow(max(dot(grain_n, normalize(v + globals.sun_direction.xyz)), 0.0), 180.0);
    let near = 1.0 - smoothstep(6.0, 28.0, distance(globals.camera.xyz, in.world));
    snow_color += globals.sun_color.rgb * glint * step(0.82, grain) * 1.6
        * near * material.params.y * shadow(in.world, geometric) * (1.0 - clamp(pressed, 0.0, 1.0))
        * step(1.5, globals.detail.y);

    // Ice: glossy, with cracks at two depths and a pale rim.

    var ice_base = mix(material.color2.rgb * 0.55, material.color2.rgb, clouds);
    ice_base = mix(ice_base, vec3<f32>(0.80, 0.93, 1.0),
        clamp(surface_crack * 0.75 + deep_crack * 0.28, 0.0, 1.0) * material.params.z);
    let ice_n = normalize(geometric + bump * 0.03);
    var ice_color = shade(in.world, ice_n, geometric, ice_base, 0.0,
        mix(0.10, 0.45, surface_crack), open);
    let rim = pow(1.0 - max(dot(ice_n, v), 0.0), 3.0);
    ice_color += material.color2.rgb * rim * globals.horizon.rgb * 0.45;

    let color = mix(ice_color, snow_color, snow) * in.color.rgb;
    return vec4<f32>(finish(color, in.world), 1.0);
}

// ----------------------------------------------------------------- ground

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
    if material.options.w > 0.5 {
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
    let part = select(1.0, max(distance(ahead, back) / whole, 0.25), material.options.w > 0.5);
    return (ground_kind(ahead, (world + step) / size) - ground_kind(back, (world - step) / size))
        / (2.0 * length(step) * part);
}

// Whether the material itself says where the path is.
fn has_path() -> bool {
    return material.emissive.x > 0.5 && material.options.w < 0.5;
}

// How far a place on the square is from the border of the path that the
// material leads through it, in parts of the square. More than zero is turf.
fn path_border(uv: vec2<f32>) -> f32 {
    let at = uv - 0.5;
    var far = abs(at.y);
    if material.emissive.x > 2.5 {
        far = min(abs(at.x), abs(at.y));
    } else if material.emissive.x > 1.5 {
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
    if material.options.w < 0.5 {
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
    let has_image = material.options.w > 0.5;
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
    let kind = material.extra.y;
    let width = max(material.extra.z, 0.02);
    let border = border_from(g, at);
    // From -1 at the path to 1 at the turf.
    let across = border.far * 2.0 / width;
    let in_band = abs(across) < BAND_END;
    // Only what shows is worth working out.
    let needs_turf = turf > 0.0 || (in_band && border.far > -0.3);
    let needs_earth = turf < 1.0 || in_band;
    let is_road = material.extra.w > 0.5 && laid > 0.0;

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
        let road = road_look(material.extra.w, at);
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
                    select(0.0, laid, material.extra.w > 0.5));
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
    if material.options.w > 0.5 {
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
        let kind = material.extra.w;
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
    let kind = material.extra.y;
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
    let kind = material.extra.y;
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
    let road = material.extra.w;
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
            near.pebbles = cells_around(p * PEBBLE_CELLS);
            for (var i = 0; i < 9; i++) {
                let pebble = near.pebbles[i];
                // The view does not get to those further away.
                let there = pebble.xy / PEBBLE_CELLS;
                let cracks_there = stones_near(there * 1.3 + fbm(there * 2.6) * 0.5);
                if distance(pebble.xy, p * PEBBLE_CELLS) > 0.8
                    || !pebble_fits(there, pebble.z, cracks_there.y - cracks_there.x) {
                    near.pebbles[i].z = 0.0;
                }
            }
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
    let in_band = abs(across) < BAND_END;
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
        let road = material.extra.w;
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
    let kind = material.extra.y;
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
    let on_gravel = abs(material.extra.w - ROAD_GRAVEL) < 0.5 && laid >= 0.5 && turf < 1.0;
    return select(0.32, 0.11, on_gravel);
}

// Set for each program. Without it, everything about bumps is left out.
override SHOWS_RELIEF: bool = false;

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

// For adding up what is seen from several sides.
fn ground_part(look: GroundLook, share: f32) -> GroundLook {
    return GroundLook(look.color * share, look.height * share, look.gloss * share,
        look.turf * share, look.tuft * share);
}

fn ground_sum(a: GroundLook, b: GroundLook) -> GroundLook {
    return GroundLook(a.color + b.color, a.height + b.height, a.gloss + b.gloss,
        a.turf + b.turf, a.tuft + b.tuft);
}

// What the light falls on.
struct GroundSurface {
    color: vec3<f32>,
    normal: vec3<f32>,
    // Without bumps.
    geometric: vec3<f32>,
    roughness: f32,
    open: f32,
    puddle: f32,
};

// Triangles in one color each.
fn plain_ground(turf: f32, turf_color: vec3<f32>,
    earth_color: vec3<f32>, has_image: bool, image_alpha: f32, border: GroundEdge) -> vec3<f32> {
    let has_road = material.extra.w > 0.5 && image_alpha > 0.5;
    let road = select(earth_color, road_plain(material.extra.w), has_road);
    // An image fades from one to the other. What is halfway goes to the
    // road, or triangles there would have a color of neither.
    let limit = select(0.5, 0.95, has_road && has_image);
    var base = mix(road, turf_color * 1.15, step(limit, turf));
    let kind = material.extra.y;
    if kind > 0.5 && image_alpha > 0.5 {
        let width = max(material.extra.z, 0.02);
        var band = road_plain(ROAD_COBBLES) * 1.3;
        if kind > EDGE_SNOW + 0.5 {
            band = road_plain(ROAD_ICE);
        } else if kind > EDGE_DIRT + 0.5 {
            band = road_plain(ROAD_SNOW);
        } else if kind > EDGE_GRASS + 0.5 {
            band = material.color2.rgb;
        } else if kind > EDGE_COBBLES + 0.5 {
            // An image has a mix of both colors there.
            band = select(turf_color * 0.8, base, has_image);
        }
        base = select(base, band, abs(border.far) < width * 0.5);
    }
    return base;
}

fn ground_surface(in: Varyings, front: bool) -> GroundSurface {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let p = in.world.xz / max(material.params.x, 0.05);
    // Fine detail fades with distance, where it would only flicker.
    let near = 1.0 / (1.0 + distance(globals.camera.xyz, in.world) * 0.05);
    let broad = fbm(p * 0.33 + 3.0);

    // Where plants grow: taken from the color image, or spread in patches.
    let sampled = textureSample(color_texture, color_sampler, in.uv);
    let image = sampled.rgb;
    let image_alpha = sampled.a;
    let world_x = dpdx(in.world);
    let world_y = dpdy(in.world);
    // How the color image moves for each meter along X and Z.
    let flat_area = world_x.x * world_y.z - world_y.x * world_x.z;
    let turned = select(1.0 / flat_area, 0.0, abs(flat_area) < 1e-12);
    let across_x = dpdx(in.spot);
    let across_y = dpdy(in.spot);
    let uv_x = (across_x * world_y.z - across_y * world_x.z) * turned;
    let uv_z = (across_y * world_x.x - across_x * world_y.x) * turned;
    let seen = image * material.color.rgb;
    let has_image = material.options.w > 0.5;
    let turf = turf_at(seen, broad, in.spot, in.world.xz, meters_per_square(uv_x, uv_z));
    let turf_color = select(material.color.rgb, seen, has_image);
    let earth_color = select(material.color2.rgb, seen, has_image);
    let laid = select(1.0, smoothstep(0.0, 1.0, (image_alpha - 0.5) * 3.0 + fbm(p * 2.0)), has_image);
    var border: GroundEdge;
    border.far = 100.0;
    if material.extra.y > 0.5 && laid > 0.01 {
        border = ground_edge(in.spot, in.world.xz, uv_x, uv_z, max(material.extra.z * 0.5, 0.06));
    }
    // There is one way through here for both looks, with loops that end early.
    // WebGL on Windows refuses a way out before or a branch around what compares
    // neighboring pixels, without a word about it.
    let plain = low_poly();
    var plain_color = vec3<f32>(0.0);
    if plain {
        plain_color = plain_ground(turf, turf_color, earth_color, has_image, image_alpha, border);
    }

    var g: GroundView;
    g.world = in.world.xz;
    g.top = in.world.xz;
    g.spot = in.spot;
    g.uv = in.uv;
    g.uv_x = uv_x;
    g.uv_z = uv_z;
    g.pixel_x = dpdx(in.uv);
    g.pixel_y = dpdy(in.uv);
    // As sharp as a line can be.
    g.footprint = max(length(world_x.xz), length(world_y.xz));
    g.border = border;
    pixel_wide = g.footprint;

    // Close by, bumps hide what is behind them and throw shadows.
    let rise = material.params.y * 0.035 * max(material.params.x, 0.05);
    let away = distance(globals.camera.xyz, in.world);
    let deep = (1.0 - smoothstep(globals.relief.z * 0.5, globals.relief.z, away))
        * smoothstep(0.5, 0.8, geometric.y) * globals.relief.w;
    // What lies here decides how deep to look, and flat roads need none of it.
    var here: GroundLook;
    here.turf = turf;
    var top = 0.0;
    // relief{ Left out for WebGL, see `without_relief` in pipelines.rs.
    if SHOWS_RELIEF && !plain && deep * rise > 0.0001 {
        top = relief_top(g, here);
    }
    // }relief
    let has_relief = SHOWS_RELIEF && top > 0.4;
    var hit: GroundHit;
    hit.at = in.world.xz;
    let e = max(g.footprint, 0.006);
    // relief{
    if has_relief {
        // At a flat angle the bumps get lower instead of the view going too
        // far, where it would meet stones that are somewhere else.
        let full = view_slide(view_direction(in.world), geometric, rise * deep);
        let lower = min(view_reach(turf, laid) / max(length(full) * top, 0.0001), 1.0);
        let slide = full * lower;
        let middle = in.world.xz - slide * (top * 0.5 - RELIEF_EVEN);
        find_near(g, middle, turf, laid);
        hit = ground_hit(in.world.xz, slide, top, geometric, rise * deep * lower, e);
    }
    // }relief

    // On steep slopes the pattern from above would be drawn out into long
    // streaks. There it is laid on from the sides, too. Most of the ground is
    // flat enough and only pays for a single side. The loop is there for
    // `ground_look` to stand in one place only: WebGL on Windows copies it into
    // every place that calls it, and took 25 instead of 8 seconds to start.
    var sides = pow(abs(geometric), vec3<f32>(6.0));
    sides = max(sides / (sides.x + sides.y + sides.z) - 0.03, vec3<f32>(0.0));
    sides /= sides.x + sides.y + sides.z;
    var look: GroundLook;
    var seen_height = 0.0;
    for (var side = 0; side < 3 && !plain; side++) {
        var share = sides.y;
        var at = hit.at;
        if side > 0 {
            let along_x = side == 1;
            share = select(sides.z, sides.x, along_x);
            if share <= 0.0 {
                continue;
            }
            g.world = select(in.world.xy, in.world.zy, along_x);
            let wide_x = select(world_x.xy, world_x.zy, along_x);
            let wide_y = select(world_y.xy, world_y.zy, along_x);
            g.footprint = max(length(wide_x), length(wide_y));
            pixel_wide = g.footprint;
            at = g.world;
        }
        let one = ground_look(g, at);
        if side == 0 {
            seen_height = one.height;
        }
        look = ground_sum(look, ground_part(one, share));
    }
    let base = look.color * in.color.rgb;
    let height = look.height;
    let edge = look.turf;
    let tuft_height = look.tuft;
    let gloss = look.gloss;

    var even = seen_height;
    if has_relief {
        even = hit.height;
    }
    // Grains that are too small to look around.
    let grain_x = clamp(dpdx(seen_height - even), -0.1, 0.1);
    let grain_y = clamp(dpdy(seen_height - even), -0.1, 0.1);

    // Bumps from the slope of the height, without needing it at more places.
    // After "Bump Mapping Unparametrized Surfaces on the GPU" by Morten Mikkelsen.
    let a = cross(world_y, geometric);
    let b = cross(geometric, world_x);
    let area = dot(world_x, a);
    // Bumps that were looked around jump from pixel to pixel. They are added
    // below, from their own slope.
    var from_above = 0.0;
    if has_relief {
        from_above = min(deep * 2.0, 1.0) * sides.y;
    }
    let calm = height - seen_height * from_above;
    var slope = (dpdx(calm) * a + dpdy(calm) * b) * sign(area);
    let strength = material.params.y * 0.035 * near * max(material.params.x, 0.05);
    if has_relief {
        // What is left of such jumps.
        slope *= min(0.6 * abs(area) / max(length(slope) * strength, 1e-9), 1.0);
    }
    var grains = (grain_x * a + grain_y * b) * sign(area) / max(abs(area), 1e-9);
    // Where the next pixel sees another bump, that is a jump and no grain.
    grains *= 1.0 - smoothstep(6.0, 14.0, length(grains));
    var n = normalize(abs(area) * geometric - slope * strength);
    if has_relief {
        // The neighbors of this pixel may see something else.
        var tilt = (vec3<f32>(hit.rises.x, 0.0, hit.rises.y) / e + grains) * rise * near;
        // The sides of stones are steeper than this pixel can show, and would
        // shine at their rim.
        tilt *= 1.0 / max(length(tilt) / 1.5, 1.0);
        n = normalize(n - tilt * from_above);
        bump_sun = mix(1.0, hit.sun, from_above);
    }

    let open = openness_at(in.clip.xy)
        * mix(1.0, mix(0.8, 1.0, tuft_height), edge * near);

    // Puddles gather in patches on level ground. Around them the ground is
    // damp: darker and a little shiny.
    let level = smoothstep(0.9, 0.985, geometric.y);
    let hollow = fbm(p * 0.42 + 21.0) + height * 0.06;
    let filled = material.extra.x * 0.72;
    let puddle = (1.0 - smoothstep(filled - 0.05, filled, hollow)) * level
        * step(0.0001, material.extra.x);
    let damp = (1.0 - smoothstep(filled, filled + 0.14, hollow)) * level
        * step(0.0001, material.extra.x);
    let wet_base = base * mix(1.0, 0.55, damp) * mix(1.0, 0.6, puddle);
    let t = globals.camera.w;
    let ripple = vec3<f32>(
        noise(p * 9.0 + vec2<f32>(t * 0.6, 0.0)) - 0.5, 0.0,
        noise(p * 9.0 + vec2<f32>(7.0, t * 0.5)) - 0.5) * 0.012;
    let wet_n = normalize(mix(n, geometric + ripple, puddle));
    let roughness = mix(mix(mix(0.9, 0.12, gloss), 0.5, damp * (1.0 - gloss)), 0.04, puddle);
    var it = GroundSurface(wet_base, wet_n, geometric, roughness, open, puddle);
    if plain {
        it = GroundSurface(plain_color * in.color.rgb, geometric, geometric, 0.95, it.open, 0.0);
    }
    return it;
}

@fragment
fn fs_ground(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let it = ground_surface(in, front);
    let color = shade(in.world, it.normal, it.geometric, it.color, 0.0, it.roughness, it.open);
    var shown = finish(color, in.world);
    if mirrors() && it.puddle > 0.0 {
        let v = normalize(globals.camera.xyz - in.world);
        let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(it.normal, v), 0.0), 5.0);
        let image = mirror_image(in.world, it.normal, 0.1);
        shown = mix(shown, image.rgb, clamp(fresnel + 0.3, 0.0, 1.0) * it.puddle * image.a);
    }
    return vec4<f32>(shown, 1.0);
}

// ----------------------------------------------------------- simple stand-ins

// For the quality "Lowest", and for graphics drivers, mostly of phones, that
// refuse the large programs above. See `simpler` in pipelines.rs. They have to
// stay small. The one for the ground is also what other things mirror of ground
// with puddles.

@fragment
fn fs_ground_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let geometric = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let p = in.world.xz / max(material.params.x, 0.05);
    let sampled = textureSample(color_texture, color_sampler, in.uv);
    let seen = sampled.rgb * material.color.rgb;
    let has_image = material.options.w > 0.5;
    let turf = turf_at(seen, fbm(p * 0.33 + 3.0), in.spot, in.world.xz, 1.0);
    // Sand, stones and the like where a road lies.
    let has_road = material.extra.w > 0.5 && (!has_image || sampled.a > 0.5);
    let earth = select(material.color2.rgb, seen, has_image);
    let bare = select(earth, road_plain(material.extra.w), has_road);
    let green = select(material.color.rgb, seen, has_image);
    let base = mix(bare, green, select(turf, step(0.95, turf), has_road && has_image));
    // Blades on turf and grains on earth, until they would flicker.
    let near = 1.0 - smoothstep(8.0, 40.0, distance(globals.camera.xyz, in.world));
    let grain = noise(p * mix(19.0, 33.0, turf)) * 0.6 + noise(p * 9.0) * 0.4;
    let color = base * in.color.rgb * mix(1.0, mix(0.68, 1.22, grain), near);
    let lit = max(dot(geometric, globals.sun_direction.xyz), 0.0) * shadow(in.world, geometric);
    let light = simple_light(color, geometric, lit) + simple_lamps(color, geometric, in.world);
    return vec4<f32>(finish(light, in.world), 1.0);
}

fn simple_light(base: vec3<f32>, n: vec3<f32>, lit: f32) -> vec3<f32> {
    let around = mix(globals.light_below.rgb, globals.light_above.rgb, n.y * 0.5 + 0.5);
    return base * (globals.sun_color.rgb * lit * 0.318 + around);
}

fn simple_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let fog = fog_share(distance(world, globals.camera.xyz));
    return encode_target(store_light(mix(color, globals.horizon.rgb, fog)));
}

// What lamps add.
fn simple_lamps(base: vec3<f32>, n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let far = max(dot(offset, offset), 0.01);
        let ratio = far / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        sum += light.color.rgb * window * window * lamp_cone(light, offset) * max(dot(n, normalize(offset)), 0.0) / far;
    }
    return base * sum * 0.318;
}

fn simple(in: Varyings, front: bool, base: vec3<f32>, glow: vec3<f32>) -> vec3<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let n = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let lit = max(dot(n, globals.sun_direction.xyz), 0.0) * shadow_on(in.world, n);
    return simple_fog(simple_light(base, n, lit) + simple_lamps(base, n, in.world) + glow, in.world);
}

@fragment
fn fs_lit_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    if (material.options.x > 0.0 && base.a < material.options.x) || is_cut(in.world) {
        discard;
    }
    let alpha = select(1.0, base.a, material.options.z > 0.5);
    if material.options.y > 0.5 {
        return vec4<f32>(encode_target(clamp(base.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), alpha);
    }
    let glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;
    return vec4<f32>(simple(in, front, base.rgb, glow), alpha);
}

@fragment
fn fs_snow_ice_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let limit = 1.0 - material.params.x;
    let snow = smoothstep(limit - 0.07, limit + 0.07, normalize(in.normal).y);
    let base = mix(material.color2.rgb, material.color.rgb, snow) * in.color.rgb;
    return vec4<f32>(simple(in, front, base, vec3<f32>(0.0)), 1.0);
}

@fragment
fn fs_grass_simple(in: Varyings) -> @location(0) vec4<f32> {
    let tip = mix(material.color2.rgb, material.color.rgb, smoothstep(0.0, 0.95, in.uv.y));
    let flower = floor(in.uv.x + 0.0005);
    let bloom = flower == GRASS_PETAL || flower == GRASS_HEART;
    // Every blade is a little lighter or darker, and dark at its foot.
    let own = mix(0.82, 1.15, fract(in.uv.x)) * mix(0.6, 1.0, in.uv.y);
    let base = select(tip * own, max(material.emissive.rgb, vec3<f32>(0.2)), bloom) * in.color.rgb;
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let lit = max(globals.sun_direction.y, 0.0) * shadow(in.world, up);
    let light = simple_light(base, up, lit) + simple_lamps(base, up, in.world);
    return vec4<f32>(simple_fog(light, in.world), 1.0);
}

@fragment
fn fs_water_simple(in: Varyings) -> @location(0) vec4<f32> {
    let v = normalize(globals.camera.xyz - in.world);
    let flat_view = pow(1.0 - abs(v.y), 3.0);
    let base = mix(mix(material.color2.rgb, material.color.rgb, 0.4),
        globals.sky.rgb * 0.5 + globals.horizon.rgb * 0.5, flat_view * 0.7);
    return vec4<f32>(simple_fog(base, in.world), 0.9);
}

@fragment
fn fs_sky_simple(in: SkyVaryings) -> @location(0) vec4<f32> {
    let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - globals.camera.xyz);
    let color = mix(globals.horizon.rgb, globals.sky.rgb, clamp(direction.y * 2.0, 0.0, 1.0));
    return vec4<f32>(encode_target(store_light(color)), 1.0);
}

// ------------------------------------------------------------------ grass

// How much of the corner shade grass takes.
const GRASS_SHADE: f32 = 0.7;

// Turns a color around the gray axis, which changes its hue and nothing else.
fn turn_hue(color: vec3<f32>, angle: f32) -> vec3<f32> {
    let axis = vec3<f32>(0.57735);
    let c = cos(angle);
    return color * c + cross(axis, color) * sin(angle) + axis * dot(axis, color) * (1.0 - c);
}

// What a vertex of a grass mesh belongs to: the whole part of its first
// texture coordinate. The rest is a random number of its plant. The mesh
// builder knows the same numbers.
const GRASS_STEM: f32 = 1.0;
const GRASS_PETAL: f32 = 2.0;
const GRASS_HEART: f32 = 3.0;
const GRASS_LEAF: f32 = 4.0;

// Flowers that the material does not want. "Flowers" says which share shows.
// And blades that the quality leaves out.
fn plant_hidden(uv_x: f32) -> bool {
    let kind = floor(uv_x);
    if kind < GRASS_STEM {
        return fract(uv_x) >= globals.detail.z && !low_poly();
    }
    return kind >= GRASS_STEM && kind < GRASS_LEAF && fract(uv_x) >= material.extra.w;
}

// A place that is never drawn, for all corners of a hidden triangle.
const NOWHERE: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// How plants thin out with the distance. The processor leaves out what cannot
// show by the same numbers, see plants.rs.
const FLOWERS_STAY: f32 = 2.0;
const LEAVES_STAY: f32 = 5.0;
const FEWEST_PLANTS: f32 = 0.12;

struct Plant {
    world: vec3<f32>,
    grown: f32, // from 0, sunk into the ground, to 1
    uv: vec2<f32>,
};

// Where a vertex of a plant is before the wind. Every plant has a random
// number, and the ones with a high number go first. What is left gets wider, so
// that the ground stays as covered as it was.
fn plant_place(v: VertexIn, i: InstanceIn) -> Plant {
    let matrix = model_matrix(i);
    var plant = Plant((matrix * vec4<f32>(v.position, 1.0)).xyz, 1.0, v.uv);
    // White means that the mesh is not sorted for this.
    if globals.plants.x <= 0.0 || all(v.color > vec4<f32>(0.99)) {
        return plant;
    }
    // From the middle of the plant to this corner, and up from its root.
    let part = (v.color.xyz * 255.0 - 127.0) / 127.0;
    let side = (matrix * vec4<f32>(part * abs(part), 0.0)).xyz;
    let up = matrix[1].xyz * v.color.w * v.color.w * 4.0;
    let root = plant.world - side - up;
    let near = globals.plants.x * length(matrix[1].xyz)
        / max(distance(root, globals.camera.xyz), 0.01);
    let share = globals.detail.z * max(near, FEWEST_PLANTS);
    let kind = floor(v.uv.x);
    let blade = kind < GRASS_STEM;
    let stay = select(select(FLOWERS_STAY, LEAVES_STAY, kind >= GRASS_LEAF), 1.0, blade);
    let rank = fract(v.uv.x) / stay;
    plant.grown = clamp((share - rank) / (0.25 * rank + 0.02), 0.0, 1.0);
    // The share of its kind that is left, compared to right here.
    let left = clamp(select(share * stay, near, blade), FEWEST_PLANTS, 1.0);
    // Blades only get wider. The others grow in every direction, so they need
    // less of it. A little more than that makes up for blades on their way
    // into the ground.
    var wider = select(inverseSqrt(left), pow(left, -1.1), blade);
    if !blade && kind < GRASS_LEAF {
        // Many large flowers would turn a far meadow into confetti.
        wider = min(wider, 1.4);
    }
    plant.world = root + up * plant.grown + side * plant.grown * wider;
    // The random number also gives blades and leaves their color. Spread over
    // what is left, it goes on showing all of them from afar.
    if blade || kind >= GRASS_LEAF {
        plant.uv.x = kind + min(fract(v.uv.x) / left, 0.998);
    }
    return plant;
}

// Where wind and passers-by put a vertex of a blade. W is how strong the gust is.
fn grass_place(v: VertexIn, i: InstanceIn, plant: Plant) -> vec4<f32> {
    var world = plant.world;
    let t = globals.camera.w * material.params.y;
    // Bushes are stiffer than blades and flowers.
    var soft = select(1.0, 0.3, floor(v.uv.x) >= GRASS_LEAF);
    if low_poly() && soft < 1.0 {
        // The sides of a lump would come apart.
        soft = 0.0;
    }
    // Broad gusts roll across the field, with a small flutter per blade.
    let gust = noise(world.xz * 0.16 - vec2<f32>(t * 0.9, t * 0.55));
    let flutter = sin(t * 5.0 + fract(v.uv.x) * 40.0 + world.x) * 0.12;
    // The tip moves most, the root stays where it is.
    let height = v.uv.y * v.uv.y * plant.grown;
    let bend = (gust * 1.3 - 0.25 + flutter) * material.params.x * height * soft;
    var pushed = 0.0;
    for (var k = 0; k < i32(globals.counts.z); k++) {
        let presence = globals.presences[k];
        let offset = world.xz - presence.xz;
        let distance = length(offset);
        let radius = presence.w;
        // Not for things that fly over the field.
        let reaches = 1.0 - smoothstep(radius, radius + 0.8, abs(presence.y - world.y));
        let push = clamp(1.0 - distance / radius, 0.0, 1.0) * reaches * material.extra.y * soft;
        if push > 0.0 {
            // Blades lie down away from it, and flat right below it.
            let away = offset / max(distance, 0.001);
            world += vec3<f32>(away.x, 0.0, away.y) * push * radius * 0.6 * height;
            world.y -= push * push * 0.42 * height;
            pushed = max(pushed, push);
        }
    }
    world += vec3<f32>(bend * 0.85, -abs(bend) * 0.25, bend * 0.5) * (1.0 - pushed * 0.8);
    return vec4<f32>(world, gust);
}

@vertex
fn vs_grass(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    let plant = plant_place(v, i);
    let place = grass_place(v, i, plant);
    out.clip = globals.view_proj * vec4<f32>(place.xyz, 1.0);
    out.world = place.xyz;
    out.normal = world_normal(model_matrix(i), unfold(v.normal));
    out.uv = plant.uv;
    out.color = vec4<f32>(i.color.rgb, place.w);
    out.origin = i.m3.xyz;
    if plant_hidden(v.uv.x) {
        out.clip = NOWHERE;
    }
    return out;
}

// For the scene depth, so that water and corners know where grass stands.
@vertex
fn vs_depth_grass(v: VertexIn, i: InstanceIn) -> @builtin(position) vec4<f32> {
    if plant_hidden(v.uv.x) {
        return NOWHERE;
    }
    return globals.view_proj * vec4<f32>(grass_place(v, i, plant_place(v, i)).xyz, 1.0);
}

@fragment
fn fs_grass(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let height = in.uv.y;
    let v = normalize(globals.camera.xyz - in.world);
    let sun = globals.sun_direction.xyz;
    let kind = floor(in.uv.x + 0.0005);
    let chance = fract(in.uv.x);
    let bloom = kind == GRASS_PETAL || kind == GRASS_HEART;
    let leaf = kind >= GRASS_LEAF;
    // Leaves of a bush keep facing outwards, whichever side shows.
    let round_n = normalize(in.normal) * select(select(-1.0, 1.0, front), 1.0, leaf);
    let blade_n = select(round_n, facet(in.world, round_n), low_poly() && leaf);
    // Mostly the ground's normal, so the field reads as one soft surface. A
    // bush is round and shows it.
    let n = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), blade_n, select(0.35, 0.8, leaf)));

    let patches = fbm(in.world.xz * 0.22);
    var tip = material.color.rgb;
    var root = material.color2.rgb;
    let warm = tip * vec3<f32>(1.35, 1.0, 0.55);
    let cool = tip * vec3<f32>(0.55, 0.85, 0.75);
    tip = mix(tip, mix(cool, warm, smoothstep(0.3, 0.7, patches)), 0.6 * material.params.z);

    // The picture of the ground, seen from above, colors what grows on it.
    let map_uv = (in.world.xz - in.origin.xz) / max(material.extra.z, 0.01) + 0.5;
    let ground = textureSample(color_texture, color_sampler, map_uv).rgb;
    let from_ground = material.params.w
        * f32(all(map_uv >= vec2<f32>(0.0)) && all(map_uv <= vec2<f32>(1.0)));
    // Only the kind of color comes from the ground. How bright blades are
    // stays what the material says, or dark soil would give dark grass.
    let gray = vec3<f32>(0.3, 0.55, 0.15);
    let ground_light = max(dot(ground, gray), 0.01);
    tip = mix(tip, ground * clamp(dot(tip, gray) / ground_light, 0.5, 6.0), from_ground);
    root = mix(root, ground * clamp(dot(root, gray) / ground_light, 0.2, 1.5), from_ground);

    // Every clump and every blade gets a hue of its own, which hides that
    // they are all the same shape.
    let clump = fbm(in.world.xz * 0.45 + 11.0) - 0.5;
    var turn = clump * 2.2 + (chance - 0.5) * 0.9;
    // Towards yellow and orange more than towards blue, which grass rarely is.
    // Never so far that green turns red or pink.
    turn = clamp(select(turn * 0.3, turn * 1.3, turn < 0.0) * material.extra.x, -0.55, 0.3);
    tip = max(turn_hue(tip, turn), vec3<f32>(0.0));
    root = max(turn_hue(root, turn * 0.6), vec3<f32>(0.0));

    tip *= mix(0.82, 1.15, chance);
    // A bush is lit from outside all around, so it is never as dark as the
    // foot of a blade.
    let low = select(0.0, 0.3, leaf);
    var base = mix(root, tip, low + (1.0 - low) * smoothstep(0.0, 0.95, height)) * in.color.rgb;
    var occlusion = mix(select(0.35, 0.6, leaf), 1.0, height);
    if bloom {
        // A third of the flowers are nearly white, a third have the
        // material's color, and a third a neighbor of it.
        var petal = material.emissive.rgb;
        petal = select(petal, vec3<f32>(1.0), dot(petal, vec3<f32>(1.0)) <= 0.0);
        let which = fract(chance * 7.31 + 0.17);
        if which < 0.34 {
            petal = mix(petal, vec3<f32>(1.0), 0.85);
        } else if which > 0.67 {
            petal = max(turn_hue(petal, 0.9), vec3<f32>(0.0));
        }
        base = select(petal, vec3<f32>(1.0, 0.56, 0.02), kind == GRASS_HEART) * in.color.rgb;
        tip = base;
        occlusion = 1.0;
    }

    // Two soft light bands give the painted look.
    let lit = shadow(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let diffuse = max(dot(n, sun), 0.0) * lit;
    let band = smoothstep(0.12, 0.30, diffuse) * 0.55 + smoothstep(0.55, 0.78, diffuse) * 0.45;
    var color = base * (globals.sun_color.rgb * band * 0.36 * (1.0 + light_pattern(in.world))
        + (globals.sky.rgb + globals.horizon.rgb) * 0.5 * globals.counts.y) * occlusion;

    // Sunlight shining through thin blades, and a sheen where gusts pass.
    let through = pow(max(dot(-v, sun), 0.0), 3.0) * height * lit;
    color += tip * globals.sun_color.rgb * through * 0.35;
    color += tip * smoothstep(0.62, 0.9, in.color.a) * height * height * 0.35 * lit;
    // Blades hide each other all the time, which is not what should show.
    // Only strong shade counts, as next to a wall or a crate.
    color *= mix(1.0, smoothstep(0.0, 0.75, openness_at(in.clip.xy)), GRASS_SHADE);
    return vec4<f32>(finish(color, in.world), 1.0);
}

// ---------------------------------------------------- sprites, billboards

fn sprite_corner(index: u32, i: InstanceIn) -> Varyings {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    let corner = corners[index];
    var out: Varyings;
    let world = model_matrix(i) * vec4<f32>(corner.x - 0.5, 0.5 - corner.y, 0.0, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = vec3<f32>(0.0, 0.0, 1.0);
    out.uv = mix(i.region.xy, i.region.zw, corner);
    out.color = i.color;
    out.origin = i.m3.xyz;
    return out;
}

// How much of a light arrives along one ray, `far` away from it.
fn flat_ray(light: FlatLight, row: i32, slot: f32, far: f32) -> f32 {
    let place = select(slot - 1024.0 * floor(slot / 1024.0), clamp(slot, 0.0, 1023.0), light.way.w > 0.5);
    let first = floor(place);
    let rays = textureLoad(extra_map, vec2<i32>(min(i32(first), 1023), row), 0);
    let into = max(vec2<f32>(far) - rays.xz, vec2<f32>(0.0));
    let behind = vec2<f32>(far) - rays.yw;
    // Light gets weaker inside of a thing, and behind it there is none.
    let inside = into / light.shade.w;
    let glow = 1.0 / (1.0 + inside * inside);
    let gone = clamp(behind / light.shade.z, vec2<f32>(0.0), vec2<f32>(1.0));
    let open = select(glow, gone * gone, behind > vec2<f32>(0.0));
    return mix(open.x, open.y, place - first);
}

fn flat_shadow(light: FlatLight, row: i32, slot: f32, far: f32) -> f32 {
    // How wide the light looks from here, in rays.
    let sun = light.way.w > 0.5;
    let wide = light.shade.y * 0.5
        * select(1024.0 / (6.2831853 * max(far, 0.2)), 512.0 / light.place.w, sun);
    // Edges are sharp next to what casts the shadow, and soft far away.
    var blocked = far;
    for (var i = -1; i <= 1; i++) {
        let at = slot + f32(i) * wide;
        let place = select(at - 1024.0 * floor(at / 1024.0), clamp(at, 0.0, 1023.0), sun);
        blocked = min(blocked, textureLoad(extra_map, vec2<i32>(min(i32(place), 1023), row), 0).y);
    }
    let gap = max(far - blocked, 0.0);
    let soft = clamp(select(gap / max(blocked, 0.2), gap * 0.25, sun), 0.0, 2.0) * wide + 0.75;
    var open = 0.0;
    for (var i = 0; i < 8; i++) {
        open += flat_ray(light, row, slot + (f32(i) - 3.5) / 3.5 * soft, far);
    }
    return mix(1.0, open / 8.0, light.shade.x);
}

// The light that falls on a sprite. `n` is where its picture faces here, and
// `uneven` is 1 if that is known.
fn light_on_sprite(world: vec3<f32>, n: vec3<f32>, uneven: f32) -> vec3<f32> {
    var light = globals.flat_light.rgb;
    for (var i = 0; i < i32(globals.flat_counts.x); i++) {
        let lamp = globals.flat_lights[i];
        if abs(world.z - lamp.place.z) > lamp.color.w {
            continue;
        }
        let offset = world.xy - lamp.place.xy;
        var far = length(offset);
        var strength = 1.0;
        var slot = 0.0;
        var to_light = vec3<f32>(-offset, lamp.way.z);
        if lamp.way.w > 0.5 {
            let along = dot(offset, lamp.way.xy);
            let across = dot(offset, vec2<f32>(-lamp.way.y, lamp.way.x));
            far = along + lamp.place.w;
            slot = (across / lamp.place.w * 0.5 + 0.5) * 1024.0;
            to_light = vec3<f32>(-lamp.way.xy, lamp.way.z);
        } else {
            let share = far / lamp.place.w;
            if share >= 1.0 {
                continue;
            }
            strength = (1.0 - share * share) * (1.0 - share * share);
            slot = (atan2(offset.y, offset.x) / 6.2831853 + 0.5) * 1024.0;
        }
        // A flat picture is as bright as its light. An uneven one is brighter
        // where it faces the light, and darker where it does not.
        let facing = max(dot(n, normalize(to_light + vec3<f32>(0.0, 0.0, 0.0001))), 0.0);
        strength *= mix(1.0, facing * 1.35, uneven);
        if strength > 0.0 && lamp.shade.x > 0.0 {
            strength *= flat_shadow(lamp, i32(globals.flat_counts.y) + i, slot, far);
        }
        light += lamp.color.rgb * strength;
    }
    return light;
}

@fragment
fn fs_sprite(in: Varyings) -> @location(0) vec4<f32> {
    var color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    let bumps = read_bump(textureSample(normal_texture, color_sampler, in.uv).xyz);
    if in.spot.x > 0.5 && globals.flat_light.w > 0.5 && color.a > 0.0 {
        let right = normalize(in.normal);
        let up = -normalize(in.origin);
        let n = right * bumps.x + up * bumps.y + vec3<f32>(0.0, 0.0, max(bumps.z, 0.01));
        var place = in.world;
        if material.options.y > 0.5 {
            // Pixel art is lit one pixel at a time, or its light would be
            // finer than its picture.
            let size = vec2<f32>(textureDimensions(color_texture));
            let missing = (floor(in.uv * size) + 0.5) / size - in.uv;
            place += in.normal * missing.x + in.origin * missing.y;
        }
        let light = light_on_sprite(place, normalize(n), material.options.x);
        color = vec4<f32>(color.rgb * light, color.a);
    }
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var plain = i;
    plain.m0.w = 0.0;
    var out = sprite_corner(index, plain);
    // Where right and down are on the picture, which may be mirrored, and how
    // far one gets there from one edge of the whole picture to the other.
    let shown = i.region.zw - i.region.xy;
    out.normal = i.m0.xyz / select(shown.x, 1.0, abs(shown.x) < 1e-6);
    out.origin = -i.m1.xyz / select(shown.y, 1.0, abs(shown.y) < 1e-6);
    // Whether light falls on it is in the last row of its matrix.
    out.spot = vec2<f32>(i.m0.w, 0.0);
    return out;
}

// ------------------------------------------------------------------ tiles

// How many tiles a block has on each side, see tiles.rs.
const BLOCK_SIDE: f32 = 64.0;

// A block of a map. Its region says which tiles it shows, counted from the
// middle of the map, and one unit of its matrix is one tile.
@vertex
fn vs_tiles(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    var plain = i;
    plain.m0.w = 0.0;
    // Neighbours work out their common corners from the same numbers, so
    // nothing opens between them.
    let place = select(i.region.xy, i.region.zw, corners[index] > vec2<f32>(0.5));
    var out: Varyings;
    let world = model_matrix(plain) * vec4<f32>(place, 0.0, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = i.m0.xyz;
    out.origin = i.m1.xyz;
    out.uv = place - floor(i.region.xy / BLOCK_SIDE) * BLOCK_SIDE;
    out.spot = out.uv;
    out.color = i.color;
    return out;
}

@fragment
fn fs_tiles(in: Varyings) -> @location(0) vec4<f32> {
    let step_x = dpdx(in.spot);
    let step_y = dpdy(in.spot);
    let place = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(BLOCK_SIDE - 0.0001));
    let tile = floor(place);
    let code = vec4<u32>(textureLoad(surface_texture, vec2<i32>(tile), 0) * 255.0 + 0.5);
    let first = code.x + code.y * 256u;
    if first == 0u {
        discard;
    }
    let frames = (code.z >> 4u) + 1u;
    let frame = u32(globals.camera.w * f32(code.w) / 8.0) % frames;
    let grid = vec2<u32>(u32(material.options.z), u32(material.options.w));
    let number = first + frame;
    let start = vec2<f32>(f32(number % grid.x), f32(number / grid.x));
    let mirrored = (code.z & 1u) != 0u;
    let upside_down = (code.z & 2u) != 0u;
    let turned = (code.z & 4u) != 0u;

    // Where this is on the picture of the tile, down from its left upper
    // corner.
    let inner = place - tile;
    var on = vec2<f32>(inner.x, 1.0 - inner.y);
    if upside_down {
        on.y = 1.0 - on.y;
    }
    if mirrored {
        on.x = 1.0 - on.x;
    }
    if turned {
        on = vec2<f32>(on.y, 1.0 - on.x);
    }
    let size = vec2<f32>(textureDimensions(color_texture)) / vec2<f32>(grid);
    var level = 0.0;
    if material.options.y > 0.5 {
        on = (floor(min(on, vec2<f32>(0.9999)) * size) + 0.5) / size;
    } else {
        // Every tile chooses for itself how small its picture is, and keeps
        // away from its edge, behind which another one begins.
        let steps = max(length(step_x * size), length(step_y * size));
        // WebGL cannot say how many sizes there are, but smooth images have all.
        let most = log2(min(size.x, size.y));
        level = clamp(log2(max(steps, 0.0001)) - 0.4, 0.0, max(most, 0.0));
        let edge = min(vec2<f32>(0.5 * exp2(ceil(level))) / size, vec2<f32>(0.5));
        on = clamp(on, edge, 1.0 - edge);
    }
    let uv = (start + on) / vec2<f32>(grid);
    var color = textureSampleLevel(color_texture, color_sampler, uv, level) * in.color;
    let glows = (code.z & 8u) != 0u;
    if !glows && globals.flat_light.w > 0.5 && color.a > 0.0 {
        var bumps = textureSampleLevel(normal_texture, color_sampler, uv, level).xyz * 2.0 - 1.0;
        if turned {
            bumps = vec3<f32>(bumps.y, -bumps.x, bumps.z);
        }
        if mirrored {
            bumps.x = -bumps.x;
        }
        if upside_down {
            bumps.y = -bumps.y;
        }
        let n = normalize(in.normal) * bumps.x + normalize(in.origin) * bumps.y
            + vec3<f32>(0.0, 0.0, max(bumps.z, 0.01));
        var world = in.world;
        if material.options.y > 0.5 {
            // One pixel at a time, like sprites.
            let missing = (floor(inner * size) + 0.5) / size - inner;
            world += in.normal * missing.x + in.origin * missing.y;
        }
        let light = light_on_sprite(world, normalize(n), material.options.x);
        color = vec4<f32>(color.rgb * light, color.a);
    }
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}

// Like a sprite, and it knows how softly it ends and how much light it takes.
// Both are in the last row of its matrix.
@vertex
fn vs_billboard(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var plain = i;
    plain.m0.w = 0.0;
    plain.m1.w = 0.0;
    var out = sprite_corner(index, plain);
    // Which way a round thing would face here. Between the corners it is
    // blended, so it must not be made one long yet.
    let away = (out.world - i.m3.xyz) * 2.0;
    out.normal = away / max(length(i.m1.xyz), 0.0001)
        + normalize(cross(i.m0.xyz, i.m1.xyz)) * 0.75;
    out.origin = vec3<f32>(i.m0.w, i.m1.w, 0.0);
    return out;
}

// One look at the shadow map, for things that are soft anyway.
fn soft_shadow(world: vec3<f32>) -> f32 {
    let map = shadow_map_at(world);
    let clip = in_shadow_map(world, map);
    if max(abs(clip.x), abs(clip.y)) > MAP_BLEND.y {
        return 1.0;
    }
    let lit = textureSampleCompareLevel(
        shadow_map, shadow_sampler, clip.xy * vec2<f32>(0.5, -0.5) + 0.5, map, clip.z);
    return mix(1.0, lit, globals.sun_direction.w * globals.shadows.z);
}

// Light that falls on smoke and dust. It wraps far around, because light also
// goes through them.
fn cloud_light(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let around = dot(n, globals.sun_direction.xyz) * 0.5 + 0.5;
    var light = globals.sun_color.rgb * around * soft_shadow(world) / 3.14159;
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let lamp = lamps.each[i];
        let offset = lamp.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.05);
        let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        let side = dot(n, offset / sqrt(distance2)) * 0.5 + 0.5;
        light += lamp.color.rgb * side * window * window * lamp_cone(lamp, offset) / distance2 / 3.14159;
    }
    let sky = mix(globals.horizon.rgb * 0.4, globals.sky.rgb * 0.5 + globals.horizon.rgb * 0.5, n.y * 0.5 + 0.5);
    return light + sky * globals.counts.y;
}

@fragment
fn fs_billboard(in: Varyings) -> @location(0) vec4<f32> {
    let color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    var opacity = color.a;
    if in.origin.x > 0.0 && globals.occlusion.z > 0.5 {
        let room = scene_distance(in.clip.xy) - view_depth(in.clip.z);
        opacity *= smoothstep(0.0, 1.0, room / in.origin.x);
    }
    var shown = encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    if in.origin.y > 0.0 {
        let shaded = color.rgb * cloud_light(in.world, normalize(in.normal));
        shown = mix(shown, finish(shaded, in.world), clamp(in.origin.y, 0.0, 1.0));
    }
    return vec4<f32>(shown, opacity);
}

// ------------------------------------------------------- finished picture

// Passes over the whole picture after it is drawn: the glow of bright places,
// the look that the environment asks for, and what being under water does.

fn to_light(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn to_screen(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

// A pixel of the picture as amounts of light. Targets that the graphics card
// does not convert hold numbers for the screen instead.
fn picture_light(uv: vec2<f32>) -> vec3<f32> {
    let stored = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb;
    if globals.sky.a < 0.5 {
        return stored;
    }
    return to_light(stored);
}

// Things up to this bright glow as they look. Beyond it, twice the light is
// twice the glow, so a flame shines far more than a white wall in the sun, which
// looks nearly as bright.
const LAMP: f32 = 3.0;
// The most that a single place can glow.
const MOST_GLOW: f32 = 12.0;

// How much a pixel glows in a picture that keeps true light. Its alpha says how
// much of it is light. The rest are sprites and other things that only show
// their own colors: white text is not a lamp.
fn true_glow(uv: vec2<f32>) -> vec3<f32> {
    let kept = textureSampleLevel(color_texture, color_sampler, uv, 0.0);
    var stored = max(kept.rgb, vec3<f32>(0.0));
    if globals.sky.a > 0.5 {
        stored = to_light(stored);
    }
    let light = stored_light(stored);
    let brightest = max(light.r, max(light.g, light.b));
    let lamp = min(max(brightest / LAMP, 1.0), MOST_GLOW);
    return screen_glow(min(stored, vec3<f32>(1.0))) * mix(1.0, lamp, clamp(kept.a, 0.0, 1.0));
}

// What is bright enough to glow, as the screen shows it.
fn screen_glow(light: vec3<f32>) -> vec3<f32> {
    let brightness = max(light.r, max(light.g, light.b));
    let threshold = globals.look_glow.y;
    return light * smoothstep(threshold, threshold + 0.25, brightness);
}

// Strong glow gets no stronger than this lets it, and keeps its color.
const GLOW_KNEE: f32 = 0.7;

fn soft_glow(glow: vec3<f32>) -> vec3<f32> {
    let brightest = max(glow.r, max(glow.g, glow.b));
    let over = max(brightest - GLOW_KNEE, 0.0);
    return glow * (min(brightest, GLOW_KNEE) + over / (1.0 + over)) / max(brightest, 0.0001);
}

// Keeps what is bright enough to glow, at a quarter of the size.
@fragment
fn fs_bloom_bright(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2<f32>(textureDimensions(color_texture));
    var light = vec3<f32>(0.0);
    var weight = 0.0;
    for (var k = 0; k < 4; k++) {
        let corner = vec2<f32>(f32(k % 2), f32(k / 2)) * 2.0 - 1.0;
        let at = clamp(uv + corner * texel, texel, 1.0 - texel);
        if keeps_light() {
            let glow = true_glow(at);
            // A single bright pixel counts less, or glitter on water would blink.
            let share = 1.0 / (1.0 + max(glow.r, max(glow.g, glow.b)));
            light += glow * share;
            weight += share;
        } else {
            light += picture_light(at);
        }
    }
    if keeps_light() {
        return vec4<f32>(light / weight, 1.0);
    }
    return vec4<f32>(screen_glow(light * 0.25), 1.0);
}

// Spreads the glow along one direction. Two of these make it round.
fn spread(uv: vec2<f32>, direction: vec2<f32>) -> vec3<f32> {
    var weights = array<f32, 5>(0.227, 0.194, 0.122, 0.054, 0.016);
    let texel = direction / vec2<f32>(textureDimensions(color_texture));
    let low = vec2<f32>(0.002);
    var sum = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb * weights[0];
    for (var k = 1; k < 5; k++) {
        // Between two pixels, so every reading blends both.
        let offset = texel * (f32(k) * 2.0 - 0.5);
        sum += textureSampleLevel(color_texture, color_sampler, clamp(uv + offset, low, 1.0 - low), 0.0).rgb * weights[k];
        sum += textureSampleLevel(color_texture, color_sampler, clamp(uv - offset, low, 1.0 - low), 0.0).rgb * weights[k];
    }
    return sum;
}

@fragment
fn fs_bloom_across(in: SkyVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(spread(in.ndc * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(1.0, 0.0)), 1.0);
}

@fragment
fn fs_bloom_down(in: SkyVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(spread(in.ndc * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0, 1.0)), 1.0);
}

// The look: glow, brightness, warmth and color as light, then contrast, fade,
// dark corners and grain as the eye sees them.
fn apply_look(stored: vec3<f32>, uv: vec2<f32>, ndc: vec2<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let encoded = globals.sky.a > 0.5;
    var light = stored;
    if encoded {
        light = to_light(stored);
    }
    let glow = textureSampleLevel(emissive_texture, color_sampler, uv, 0.0).rgb * globals.look_glow.x;
    if keeps_light() {
        // Exposure works on light, before film turns it into a picture.
        light = clamp(film(stored_light(light) * globals.look.x), vec3<f32>(0.0), vec3<f32>(1.0))
            + soft_glow(glow) * globals.look.x;
    } else {
        light = (light + glow) * globals.look.x;
    }
    let warmth = globals.look.w * 0.3;
    light *= vec3<f32>(1.0 + warmth, 1.0, 1.0 - warmth);
    let gray = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    light = max(mix(vec3<f32>(gray), light, globals.look.z), vec3<f32>(0.0));

    var seen = to_screen(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)));
    // More contrast bends the dark end instead of cutting it off, so that a
    // night keeps its shapes.
    let strength = globals.look.y;
    let straight = (seen - 0.5) * strength + 0.5;
    let bent = 0.5 * pow(max(seen * 2.0, vec3<f32>(0.0)), vec3<f32>(strength));
    seen = select(straight, bent, (seen < vec3<f32>(0.5)) & vec3<bool>(strength > 1.0));
    let fade = globals.look_glow.w;
    seen = seen * (1.0 - fade * 0.14) + fade * 0.07;
    seen *= 1.0 - globals.look_glow.z * smoothstep(0.3, 1.7, dot(ndc, ndc));
    let grain = fract(52.9829189 * fract(dot(pixel + fract(globals.camera.w) * 61.0, vec2<f32>(0.06711056, 0.00583715))));
    seen += (grain - 0.5) * globals.look_grain.x * 0.07;
    seen = clamp(seen, vec3<f32>(0.0), vec3<f32>(1.0));
    if encoded {
        return seen;
    }
    return to_light(seen);
}

// Brightness as the eye sees it, roughly.
fn brightness(color: vec3<f32>) -> f32 {
    let seen = dot(color, vec3<f32>(0.299, 0.587, 0.114));
    return select(sqrt(max(seen, 0.0)), seen, globals.sky.a > 0.5);
}

// Finds stairs along edges in the finished picture and blends along them.
// After "FXAA" by Timothy Lottes, in its short form.
fn smooth_edges(uv: vec2<f32>, here: vec3<f32>) -> vec3<f32> {
    let pixel = 1.0 / vec2<f32>(textureDimensions(color_texture));
    let nw = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(-0.5, -0.5) * pixel, 0.0).rgb);
    let ne = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(0.5, -0.5) * pixel, 0.0).rgb);
    let sw = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(-0.5, 0.5) * pixel, 0.0).rgb);
    let se = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(0.5, 0.5) * pixel, 0.0).rgb);
    let middle = brightness(here);
    let least = min(middle, min(min(nw, ne), min(sw, se)));
    let most = max(middle, max(max(nw, ne), max(sw, se)));
    if most - least < max(0.03, most * 0.1) {
        return here;
    }
    var way = vec2<f32>(sw + se - nw - ne, nw + sw - ne - se);
    let soft = max((nw + ne + sw + se) * 0.03, 0.008);
    way = clamp(way / (min(abs(way.x), abs(way.y)) + soft), vec2<f32>(-8.0), vec2<f32>(8.0)) * pixel;
    let near = 0.5 * (textureSampleLevel(color_texture, color_sampler, uv - way / 6.0, 0.0).rgb
        + textureSampleLevel(color_texture, color_sampler, uv + way / 6.0, 0.0).rgb);
    let wide = near * 0.5 + 0.25 * (textureSampleLevel(color_texture, color_sampler, uv - way * 0.5, 0.0).rgb
        + textureSampleLevel(color_texture, color_sampler, uv + way * 0.5, 0.0).rgb);
    let found = brightness(wide);
    return select(wide, near, found < least || found > most);
}

// Letters from thin to thick, 5 dots wide and 6 high, a bit for each dot from the
// left upper one: space . : + = o % 8 M # @ and then | / - and the other slash.
const LETTERS: i32 = 11;

fn letter_dots(letter: i32) -> u32 {
    switch letter {
        case 1: { return 0x18c00000u; }
        case 2: { return 0x0c6018c0u; }
        case 3: { return 0x084f9080u; }
        case 4: { return 0x01f003e0u; }
        case 5: { return 0x1d18c5c0u; }
        case 6: { return 0x32d11173u; }
        case 7: { return 0x1d18ba2eu; }
        case 8: { return 0x2318d771u; }
        case 9: { return 0x15f52beau; }
        case 10: { return 0x3c1ed72eu; }
        case 11: { return 0x08421084u; }
        case 12: { return 0x02222110u; }
        case 13: { return 0x00007c00u; }
        case 14: { return 0x20820841u; }
        default: { return 0u; }
    }
}

// The part of the picture that a letter covers: its middle, its color, and how much
// brighter it gets to the right and down.
struct LetterPart {
    middle: vec2<f32>,
    color: vec3<f32>,
    slope: vec2<f32>,
}

// How many pixels of the screen a letter takes, with the gaps around it.
fn letter_cell() -> vec2<f32> {
    return vec2<f32>(0.75, 1.0) * globals.light_below.w;
}

// `place` is in pixels of the screen. Only reads the picture: compilers for WebGL write
// out every round of a loop, and give up if there is much in it.
fn letter_part(uv: vec2<f32>, place: vec2<f32>) -> LetterPart {
    let cell = letter_cell();
    let corner = floor(place / cell) * cell;
    let per_pixel = uv / place;
    let low = 0.5 / vec2<f32>(textureDimensions(color_texture));
    var part = LetterPart(clamp((corner + cell * 0.5) * per_pixel, low, 1.0 - low), vec3<f32>(0.0), vec2<f32>(0.0));
    for (var at = 0; at < 9; at++) {
        let from_middle = vec2<f32>(f32(at % 3), f32(at / 3)) - 1.0;
        let spot = clamp((corner + cell * (0.5 + from_middle / 3.0)) * per_pixel, low, 1.0 - low);
        let color = textureSampleLevel(color_texture, color_sampler, spot, 0.0).rgb;
        part.color += color / 9.0;
        part.slope += from_middle * min(brightness(color), 1.0) / 3.0;
    }
    return part;
}

// The picture as colored letters. Each stands for the part that it covers: thick ones
// where it is bright, and lines where an edge runs through.
fn letter_at(place: vec2<f32>, part: LetterPart, color: vec3<f32>) -> vec3<f32> {
    let cell = letter_cell();
    let corner = floor(place / cell) * cell;
    let slope = part.slope;
    var seen = color;
    if globals.sky.a < 0.5 {
        seen = to_screen(seen);
    }
    let bright = dot(seen, vec3<f32>(0.299, 0.587, 0.114));
    var letter = i32(clamp(bright * 1.1, 0.0, 0.999) * f32(LETTERS));
    if length(slope) > 0.16 {
        // The line goes along the edge, across the slope of the light.
        let across = abs(normalize(slope));
        if across.x > 0.92 {
            letter = 11;
        } else if across.y > 0.92 {
            letter = 13;
        } else {
            letter = select(14, 12, slope.x * slope.y > 0.0);
        }
    }
    let dot_at = vec2<i32>(floor((place - corner) / cell.y * 8.0));
    var ink = 0.0;
    if dot_at.x < 5 && dot_at.y >= 1 && dot_at.y < 7 {
        ink = f32((letter_dots(letter) >> u32((dot_at.y - 1) * 5 + dot_at.x)) & 1u);
    }
    // The letter has the full color, and behind it is most of the same. Where nothing
    // happens the letters are calm, so that figures and edges stand out.
    let most = max(max(seen.r, max(seen.g, seen.b)), 0.001);
    let full = seen / most * mix(0.45, 1.0, sqrt(most));
    let loud = mix(0.7, 1.0, smoothstep(0.02, 0.14, length(slope)));
    let shown = mix(seen * 0.54, full, ink * loud);
    if globals.sky.a < 0.5 {
        return to_light(shown);
    }
    return shown;
}

@fragment
fn fs_finish(in: SkyVaryings) -> @location(0) vec4<f32> {
    let letters = globals.light_below.w > 0.5;
    var uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    var ndc = in.ndc;
    // Images can be clear where nothing is.
    let here = textureSampleLevel(color_texture, color_sampler, uv, 0.0);
    var color = here.rgb;
    var part: LetterPart;
    if letters {
        part = letter_part(uv, in.clip.xy);
        color = part.color;
        uv = part.middle;
        ndc = (uv - 0.5) * vec2<f32>(2.0, -2.0);
    } else if globals.look_grain.w > 0.5 {
        color = smooth_edges(uv, color);
    }
    if globals.counts.w > 0.5 {
        // Only the part of the glass that is below the waves, with a dark line
        // where the water clings to it.
        let far = globals.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
        let direction = normalize(far.xyz / far.w - globals.camera.xyz);
        let depth = lens_depth(direction);
        let wet = smoothstep(-0.002, 0.002, depth);
        color = mix(color, under_water_view(uv, ndc, direction), wet);
        color *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 0.006, abs(depth))) * f32(depth > -0.5);
    }
    if globals.look_grain.y > 0.5 {
        color = apply_look(color, uv, ndc, in.clip.xy);
    }
    if letters {
        color = letter_at(in.clip.xy, part, color);
    }
    return vec4<f32>(color, select(1.0, here.a, globals.sky_image.y > 0.5));
}

// What being below the surface does to the picture: it sways, the colors
// part a little at the edges, and light falls in from above.
fn under_water_view(uv: vec2<f32>, ndc: vec2<f32>, direction: vec3<f32>) -> vec3<f32> {
    let t = globals.camera.w;
    let sway = vec2<f32>(
        sin(uv.y * 17.0 + t * 1.7) + sin(uv.y * 41.0 - t * 2.3) * 0.4,
        cos(uv.x * 13.0 + t * 1.3) + cos(uv.x * 37.0 + t * 2.9) * 0.4) * 0.0032;
    let rim = dot(ndc, ndc);
    let split = ndc * rim * 0.004;
    let low = vec2<f32>(0.002);
    let high = vec2<f32>(0.998);
    var color = vec3<f32>(
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway + split, low, high), 0.0).r,
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway, low, high), 0.0).g,
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway - split, low, high), 0.0).b);

    // Beams that fan out from where the sun stands above the water.
    // Beams run parallel, so they also seem to meet on the far side, down on
    // the ground. There they are long gone: the light fades on its way.
    let sun = globals.sun_direction.xyz;
    let side = normalize(cross(sun, vec3<f32>(0.31, 0.17, 0.94)));
    let around = vec2<f32>(dot(direction, side), dot(direction, cross(sun, side)));
    let turn = around / max(length(around), 0.0001);
    let beams = smoothstep(0.52, 0.85,
        noise(turn * 7.0 + vec2<f32>(t * 0.25, 40.0)) * 0.6
        + noise(turn * 19.0 + vec2<f32>(80.0, -t * 0.35)) * 0.4);
    let from_sun = dot(direction, sun);
    let reach = smoothstep(-0.35, 0.75, from_sun) * smoothstep(-0.55, 0.15, direction.y)
        * smoothstep(0.0, 0.12, length(around)) * clamp(sun.y * 2.0, 0.0, 1.0);
    color += vec3<f32>(0.55, 0.85, 0.80) * beams * reach * 0.16;

    color *= mix(1.0, 0.7, smoothstep(0.35, 1.9, rim));
    return color;
}
