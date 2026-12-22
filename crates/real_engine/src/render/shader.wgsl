struct PointLight {
    position_range: vec4<f32>,
    color: vec4<f32>,
};

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera: vec4<f32>,        // position, time
    sun_direction: vec4<f32>, // towards the sun, shadows on
    sun_color: vec4<f32>,
    sky: vec4<f32>,           // color, target needs sRGB encoding
    horizon: vec4<f32>,       // color, fog density
    counts: vec4<f32>,        // point lights, ambient, presences, the camera may be under water
    shadows: vec4<f32>,       // size of a shadow pixel, softness, strength, scene color can be read
    occlusion: vec4<f32>,     // strength, radius, scene depth can be read, openness can be read
    depth: vec4<f32>,         // turns a stored depth into a distance, see view_depth
    water: vec4<f32>,         // height of the surface, how far one sees, light pattern, there is water
    water_area: vec4<f32>,    // lowest x and z, highest x and z
    water_color: vec4<f32>,
    water_deep: vec4<f32>,
    water_waves: vec4<f32>,   // height, speed and size of the waves
    trails: vec4<f32>,        // middle x and z, width, there are trails
    look: vec4<f32>,          // exposure, contrast, saturation, temperature
    look_glow: vec4<f32>,     // bloom, bloom threshold, vignette, fade
    look_grain: vec4<f32>,    // grain, the look changes the picture, low-poly style
    presences: array<vec4<f32>, 8>, // position, radius
    points: array<PointLight, 8>,
};

struct Material {
    color: vec4<f32>,
    color2: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
    options: vec4<f32>,       // cutout limit, unlit, see-through, has a color image
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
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
@group(0) @binding(5) var trail_map: texture_2d<f32>;     // pressed snow in red, piled snow in green
@group(0) @binding(6) var trail_sampler: sampler;

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var color_texture: texture_2d<f32>;
@group(1) @binding(2) var color_sampler: sampler;
@group(1) @binding(3) var normal_texture: texture_2d<f32>;
@group(1) @binding(4) var surface_texture: texture_2d<f32>; // shading, roughness, metal
@group(1) @binding(5) var emissive_texture: texture_2d<f32>;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(9) color: vec4<f32>,
};

struct InstanceIn {
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) color: vec4<f32>,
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
fn world_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let x = m[0].xyz;
    let y = m[1].xyz;
    let z = m[2].xyz;
    let mirrored = dot(x, cross(y, z)) < 0.0;
    return select(1.0, -1.0, mirrored)
        * normalize(cross(y, z) * n.x + cross(z, x) * n.y + cross(x, y) * n.z);
}

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 17.0) * 0.3 + noise(p * 4.3 + 41.0) * 0.15;
}

fn sky_color(direction: vec3<f32>) -> vec3<f32> {
    let up = clamp(direction.y, 0.0, 1.0);
    var color = mix(globals.horizon.rgb, globals.sky.rgb, pow(up, 0.55));
    let sun = max(dot(direction, globals.sun_direction.xyz), 0.0);
    color += globals.sun_color.rgb * (pow(sun, 900.0) * 2.0 + pow(sun, 24.0) * 0.05);
    return color;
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

// How far in front of the camera its glass is taken to be.
const LENS: f32 = 0.15;

// How deep below the waves the glass of the camera is where it looks in this
// direction. Negative above them. Waves pass over the glass, so one picture
// can be under water in its lower part and above it in the rest.
fn lens_depth(direction: vec3<f32>) -> f32 {
    if globals.counts.w < 0.5 {
        return -1.0;
    }
    let place = globals.camera.xyz + direction * LENS;
    let area = globals.water_area;
    if place.x < area.x || place.z < area.y || place.x > area.z || place.z > area.w {
        return -1.0;
    }
    let size = max(globals.water_waves.z, 0.01);
    let wave = waves(place.xz / size, globals.camera.w * globals.water_waves.y).x;
    return globals.water.x + wave * globals.water_waves.x - place.y;
}

// ACES curve fit by Krzysztof Narkowicz.
fn finish(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let fog = 1.0 - exp(-length(offset) * globals.horizon.a);
    var fogged = mix(color, globals.horizon.rgb, fog);
    if lens_depth(offset / max(length(offset), 0.0001)) > 0.0 {
        fogged = under_water(color, offset);
    }
    let x = fogged * 0.8;
    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return encode_target(clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let clip = globals.light_view_proj * vec4<f32>(world + normal * 0.04, 1.0);
    let uv = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
    // The sampler already blends four pixels, so a spread of zero is still smooth.
    let texel = globals.shadows.x * globals.shadows.y;
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            lit += textureSampleCompareLevel(
                shadow_map, shadow_sampler,
                uv + vec2<f32>(f32(x), f32(y)) * texel, clip.z - 0.0004);
        }
    }
    let edge = max(abs(clip.x), abs(clip.y));
    let outside = smoothstep(0.85, 1.0, edge);
    let strength = globals.sun_direction.w * globals.shadows.z;
    return mix(1.0, mix(lit / 9.0, 1.0, outside), strength);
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

// A different number for every pixel that still looks even from afar.
// "Interleaved gradient noise" by Jorge Jimenez.
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// Steps along a mirrored ray, each a little longer than the one before.
const MIRROR_STEPS: i32 = 30;
const MIRROR_GROWTH: f32 = 1.15;
// Surfaces rougher than this mirror nothing.
const MIRROR_ROUGHEST: f32 = 0.45;

// Whether this picture can show mirror images at all.
fn mirrors() -> bool {
    return globals.shadows.w > 0.5;
}

// What a surface mirrors, found on the screen: follows the mirrored ray until
// it goes behind something in the scene depth, and takes the color there.
// Alpha is 0 when the ray leaves the screen or hits nothing, and the caller
// shows the sky instead. `blur` spreads the image, for surfaces that are not
// quite smooth. The color is finished, as the picture shows it.
fn mirror_image(pixel: vec2<f32>, world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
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
    let start = world + n * 0.03;
    var stride = 0.1 * (1.0 + distance(globals.camera.xyz, world) * 0.04);
    // Starting at a different place in every pixel turns steps into fine grain.
    var travelled = stride * pixel_noise(pixel);
    var before = 0.0;
    var hit = vec3<f32>(0.0, 0.0, -1.0);
    for (var k = 0; k < MIRROR_STEPS; k++) {
        let clip = globals.view_proj * vec4<f32>(start + ray * travelled, 1.0);
        if clip.w <= 0.0 {
            break;
        }
        let ndc = clip.xyz / clip.w;
        let uv = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
            break;
        }
        let behind = view_depth(ndc.z)
            - view_depth(textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x);
        // Far behind means the ray passed behind something, not into it.
        if behind > 0.0 && behind < stride * 1.5 + 0.25 {
            hit = vec3<f32>(uv, travelled);
            break;
        }
        before = travelled;
        travelled += stride;
        stride *= MIRROR_GROWTH;
    }
    if hit.z < 0.0 {
        return vec4<f32>(0.0);
    }
    // Halve the last step a few times to find where the ray went in.
    var near = before;
    var far = hit.z;
    for (var k = 0; k < 5; k++) {
        let middle = (near + far) * 0.5;
        let clip = globals.view_proj * vec4<f32>(start + ray * middle, 1.0);
        let ndc = clip.xyz / clip.w;
        let uv = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
        let behind = view_depth(ndc.z)
            - view_depth(textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x);
        if behind > 0.0 {
            far = middle;
            hit = vec3<f32>(uv, middle);
        } else {
            near = middle;
        }
    }
    let uv = hit.xy;
    // Images fade out towards the edge of the screen, where they would end.
    let edge = min(uv, 1.0 - uv);
    let inside = smoothstep(0.0, 0.07, edge.x) * smoothstep(0.0, 0.07, edge.y);
    let spread = blur * (0.004 + 0.02 * clamp(hit.z * 0.1, 0.0, 1.0));
    var color = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    if spread > 0.0 {
        color = (color
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread, spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread * 0.6, spread), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread, -spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread * 0.6, -spread), 0.0).rgb) / 5.0;
    }
    return vec4<f32>(color, inside * visible);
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
    if globals.water.w < 0.5 || below <= 0.0 || !inside || low_poly() {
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

fn shade(
    world: vec3<f32>, n: vec3<f32>, geometric: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness_in: f32, openness: f32,
) -> vec3<f32> {
    let roughness = clamp(roughness_in, 0.045, 1.0);
    let v = normalize(globals.camera.xyz - world);
    var color = light_term(n, v, globals.sun_direction.xyz, base, metallic, roughness)
        * globals.sun_color.rgb * shadow(world, geometric) * (1.0 + light_pattern(world));

    for (var i = 0; i < i32(globals.counts.x); i++) {
        let light = globals.points[i];
        let offset = light.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.01);
        let ratio = distance2 / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        color += light_term(n, v, normalize(offset), base, metallic, roughness)
            * light.color.rgb * window * window / distance2;
    }

    // Corners also get a little less direct light. That is not how light
    // works, but without it shade only shows where the sun does not reach.
    color *= mix(1.0, openness, DIRECT_SHADE);

    // Light from the sky above and the ground below.
    let ground = globals.horizon.rgb * vec3<f32>(0.34, 0.32, 0.28);
    let irradiance = mix(ground, globals.sky.rgb * 0.5 + globals.horizon.rgb * 0.5, n.y * 0.5 + 0.5);
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let nv = max(dot(n, v), 0.0);
    let fresnel = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(1.0 - nv, 5.0);
    let reflected = mix(sky_color(reflect(-v, n)), irradiance, roughness);
    color += (irradiance * base * (1.0 - metallic) + reflected * fresnel) * globals.counts.y * openness;
    return color;
}

// ---------------------------------------------------------------- shadows

@vertex
fn vs_shadow(v: VertexIn, i: InstanceIn) -> @builtin(position) vec4<f32> {
    return globals.light_view_proj * model_matrix(i) * vec4<f32>(v.position, 1.0);
}

@vertex
fn vs_shadow_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> @builtin(position) vec4<f32> {
    return globals.light_view_proj * skin_matrix(i, b) * vec4<f32>(v.position, 1.0);
}

struct CutoutVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};

fn cutout_shadow(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> CutoutVaryings {
    var out: CutoutVaryings;
    out.clip = globals.light_view_proj * m * vec4<f32>(v.position, 1.0);
    out.uv = v.uv;
    out.alpha = v.color.a * i.color.a * material.color.a;
    return out;
}

@vertex
fn vs_shadow_cutout(v: VertexIn, i: InstanceIn) -> CutoutVaryings {
    return cutout_shadow(v, i, model_matrix(i));
}

@vertex
fn vs_shadow_cutout_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> CutoutVaryings {
    return cutout_shadow(v, i, skin_matrix(i, b));
}

@fragment
fn fs_shadow_cutout(in: CutoutVaryings) {
    if textureSample(color_texture, color_sampler, in.uv).a * in.alpha < material.options.x {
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

fn cutout_depth(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> CutoutVaryings {
    var out = cutout_shadow(v, i, m);
    out.clip = globals.view_proj * m * vec4<f32>(v.position, 1.0);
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
    return vec4<f32>(finish(sky_color(direction), globals.camera.xyz), 1.0);
}

// ------------------------------------------------------------------ lines

struct LineVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> LineVaryings {
    var out: LineVaryings;
    out.clip = globals.view_proj * vec4<f32>(position, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs_line(in: LineVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(encode_target(in.color.rgb), in.color.a);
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
    let world = m * vec4<f32>(v.position, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = world_normal(m, v.normal);
    out.uv = v.uv;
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

@fragment
fn fs_lit(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    let bump = textureSample(normal_texture, color_sampler, in.uv).xyz * 2.0 - 1.0;
    let surface = textureSample(surface_texture, color_sampler, in.uv).rgb;
    let glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;

    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let bent = bend_normal(
        geometric, in.world, in.uv, vec3<f32>(bump.xy * material.params.z, max(bump.z, 0.01)));
    let n = select(bent, geometric, low_poly());
    let edge = max(fwidth(base.a), 0.0001);

    var alpha = select(1.0, base.a, material.options.z > 0.5);
    if material.options.x > 0.0 {
        alpha = clamp((base.a - material.options.x) / edge + 0.5, 0.0, 1.0);
        if alpha <= 0.0 {
            discard;
        }
    }
    if material.options.y > 0.5 {
        let plain = clamp(base.rgb + glow, vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(encode_target(plain), alpha);
    }
    let openness = mix(1.0, surface.r, material.params.w)
        * openness_at(in.clip.xy);
    let metallic = material.params.x * surface.b;
    let roughness = material.params.y * surface.g;
    let color = shade(in.world, n, geometric, base.rgb, metallic, roughness, openness) + glow;
    var shown = finish(color, in.world);
    // Smooth surfaces mirror what is on the screen.
    let smoothness = 1.0 - smoothstep(0.05, MIRROR_ROUGHEST, roughness);
    if mirrors() && smoothness > 0.0 {
        let v = normalize(globals.camera.xyz - in.world);
        let f0 = mix(vec3<f32>(0.04), base.rgb, metallic);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
        let image = mirror_image(in.clip.xy, in.world, n, roughness / MIRROR_ROUGHEST);
        let amount = clamp(fresnel + material.extra.x, vec3<f32>(0.0), vec3<f32>(1.0));
        shown = mix(shown, image.rgb, amount * smoothness * image.a * openness);
    }
    return vec4<f32>(shown, alpha);
}

// ------------------------------------------------------------------ water

// Height and slope of the surface: x = height, yz = d/dx and d/dz.
fn waves(p: vec2<f32>, t: f32) -> vec3<f32> {
    var directions = array<vec2<f32>, 5>(
        vec2<f32>(0.80, 0.60), vec2<f32>(-0.45, 0.89), vec2<f32>(0.98, -0.20),
        vec2<f32>(0.24, -0.97), vec2<f32>(-0.83, -0.56));
    var sum = vec3<f32>(0.0);
    var frequency = 0.55;
    var amplitude = 0.5;
    for (var i = 0; i < 5; i++) {
        let d = directions[i];
        // Longer waves travel faster, as they do in deep water.
        let phase = dot(d, p) * frequency + t * sqrt(9.8 * frequency) * 0.5;
        sum += vec3<f32>(sin(phase), d * cos(phase) * frequency) * amplitude;
        frequency *= 1.83;
        amplitude *= 0.52;
    }
    return sum;
}

@vertex
fn vs_water(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    var world = (model_matrix(i) * vec4<f32>(v.position, 1.0)).xyz;
    let size = max(material.params.z, 0.01);
    let wave = waves(world.xz / size, globals.camera.w * material.params.y);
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
    let detail = select(1.0 / (1.0 + length(to_camera) * 0.05), 0.0, plain);
    let flat_n = facet(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let e = 0.08;
    let ripple_p = p * 2.6 + vec2<f32>(t * 0.45, t * 0.3);
    let r0 = fbm(ripple_p);
    let ripple = vec2<f32>(
        fbm(ripple_p + vec2<f32>(e, 0.0)) - r0,
        fbm(ripple_p + vec2<f32>(0.0, e)) - r0) / e;
    let ring = rings(in.world, t) * material.extra.w;
    let slope = waves(p, t).yz * material.params.x / size + ripple * 0.10 * detail + ring.xy;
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
    let thickness = max(scene_distance(in.clip.xy) - surface, 0.0);
    // Waves bend the view of what lies below, more where the water is deeper.
    let size_px = vec2<f32>(textureDimensions(scene_color));
    var below_px = in.clip.xy + n.xz * vec2<f32>(1.0, -1.0) * size_px.y * 0.06
        * clamp(thickness, 0.0, 1.5) / (1.0 + surface * 0.15);
    below_px = clamp(below_px, vec2<f32>(0.5), size_px - 0.5);
    // Not when that would show something in front of the water.
    var seen_through = scene_distance(below_px) - surface;
    if seen_through <= 0.0 {
        below_px = in.clip.xy;
        seen_through = thickness;
    }
    let reach = max(material.extra.y, 0.05);
    let murk = 1.0 - exp(-seen_through / reach);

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
    color += globals.sun_color.rgb * pow(max(dot(n, h), 0.0), 420.0) * 2.2 * lit;

    // Foam is a thin lace that only gathers on the highest crests.
    let foam_p = p * 1.9 - vec2<f32>(t * 0.12, t * 0.08);
    let foam_noise = fbm(foam_p * 1.6);
    let lace = 1.0 - smoothstep(0.03, 0.22, cracks(foam_p * 1.7 + foam_noise * 1.3));
    let gather = smoothstep(0.72, 1.15, crest * 0.8 + foam_noise * 0.5);
    var foam = gather * mix(lace, 1.0, gather * 0.35) * material.params.w;

    // Along the shore: a solid edge, and lines that wander towards the land.
    let shore = max(material.extra.x, 0.0001);
    let near = thickness / shore + (foam_noise - 0.5) * 0.7;
    let edge = 1.0 - smoothstep(0.10, 0.32, near);
    let lines = smoothstep(0.55, 0.9, sin(near * 9.0 + t * 1.6 + foam_noise * 4.0))
        * (1.0 - smoothstep(0.3, 1.0, near)) * mix(0.35, 1.0, lace);
    foam += max(edge, lines) * step(0.0001, material.extra.x) * step(thickness, shore * 4.0);
    // The low-poly style has one clean band along the shore.
    foam = select(foam, 0.9 * step(thickness, shore * 0.35 * (1.0 + 0.3 * sin(t * 1.4)))
        * step(0.0001, material.extra.x), plain);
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
    let image = mirror_image(in.clip.xy, in.world, mirror_n, 0.25);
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
    out.clouds = fbm(deep * 1.7 + 5.0);
    out.surface_crack = 1.0 - smoothstep(0.0, 0.035, cracks(p * 1.1 + fbm(p * 3.0) * 0.35));
    out.deep_crack = 1.0 - smoothstep(0.0, 0.10, cracks(deep * 2.1 + 9.0));
    out.bump = vec2<f32>(
        fbm((p + vec2<f32>(e, 0.0)) * 2.4) - center,
        fbm((p + vec2<f32>(0.0, e)) * 2.4) - center) / e;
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
    let texel = 1.0 / vec2<f32>(textureDimensions(trail_map));
    // From afar single pixels would flicker, so trails fade out there.
    let near = 1.0 - smoothstep(35.0, 70.0, distance(globals.camera.xyz, world));
    let here = textureSampleLevel(trail_map, trail_sampler, uv, 0.0).rg;
    let right = textureSampleLevel(trail_map, trail_sampler, uv + vec2<f32>(texel.x, 0.0), 0.0).rg;
    let left = textureSampleLevel(trail_map, trail_sampler, uv - vec2<f32>(texel.x, 0.0), 0.0).rg;
    let front = textureSampleLevel(trail_map, trail_sampler, uv + vec2<f32>(0.0, texel.y), 0.0).rg;
    let back = textureSampleLevel(trail_map, trail_sampler, uv - vec2<f32>(0.0, texel.y), 0.0).rg;
    // Only on ground that faces up; walls keep no footprints.
    let flat = smoothstep(0.45, 0.8, n.y) * near;
    let height_x = (right.g - right.r) - (left.g - left.r);
    let height_z = (front.g - front.r) - (back.g - back.r);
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
        * near * material.params.y * shadow(in.world, geometric) * (1.0 - clamp(pressed, 0.0, 1.0));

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
    let cell = floor(p);
    var best = vec2<f32>(8.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2<f32>(f32(x), f32(y));
            let d = distance(p, c + cell_point(c));
            if d < best.x {
                best = vec2<f32>(d, hash2(c + 91.7));
            }
        }
    }
    return best;
}

@fragment
fn fs_ground(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let p = in.world.xz / max(material.params.x, 0.05);
    // Fine detail fades with distance, where it would only flicker.
    let near = 1.0 / (1.0 + distance(globals.camera.xyz, in.world) * 0.05);
    let broad = fbm(p * 0.33 + 3.0);

    // Where plants grow: taken from the color image, or spread in patches.
    let image = textureSample(color_texture, color_sampler, in.uv).rgb;
    let seen = image * material.color.rgb;
    let from_image = smoothstep(0.52, 0.66, seen.g / max(seen.r, 0.001))
        * smoothstep(1.0, 1.5, seen.g / max(seen.b, 0.001));
    let patchy = 1.0 - smoothstep(0.0, 0.16, (broad - 0.5) * 2.0 + material.params.w * 2.0 - 1.0);
    let has_image = material.options.w > 0.5;
    let turf = select(patchy, from_image, has_image);
    let turf_color = select(material.color.rgb, seen, has_image);
    let earth_color = select(material.color2.rgb, seen, has_image);
    if low_poly() {
        let base = mix(earth_color, turf_color * 1.15, step(0.5, turf)) * in.color.rgb;
        let color = shade(in.world, geometric, geometric, base, 0.0, 0.95, openness_at(in.clip.xy));
        return vec4<f32>(finish(color, in.world), 1.0);
    }

    // Turf: short strokes in two directions that read as blades lying over
    // each other, with lighter and darker clumps.
    let q = p * 3.0;
    let stroke_a = noise(vec2<f32>(dot(q, vec2<f32>(0.8, 0.6)) * 2.2, dot(q, vec2<f32>(-0.6, 0.8)) * 9.0));
    let stroke_b = noise(vec2<f32>(dot(q, vec2<f32>(-0.5, 0.87)) * 2.2, dot(q, vec2<f32>(-0.87, -0.5)) * 11.0) + 13.0);
    let clump = fbm(p * 2.3 + 5.0);
    let tuft_height = clamp(stroke_a * 0.5 + stroke_b * 0.4 + noise(p * 33.0) * 0.25 - 0.08, 0.0, 1.0);
    var grown = turf_color * mix(0.66, 1.2, tuft_height) * mix(0.84, 1.14, clump);
    grown = mix(grown, grown * vec3<f32>(1.25, 1.08, 0.55), smoothstep(0.55, 0.8, broad) * 0.5);

    // Earth: darker damp places, fine grains, thin cracks and round pebbles.
    let grain = noise(p * 46.0) * 0.6 + noise(p * 19.0) * 0.4;
    let crack = (1.0 - smoothstep(0.0, 0.05, cracks(p * 1.3 + fbm(p * 2.6) * 0.5)))
        * smoothstep(0.35, 0.6, fbm(p * 0.7 + 9.0));
    let stone = nearest_point(p * 3.4);
    let is_stone = step(1.0 - 0.3 * clamp(material.params.z, 0.0, 3.0), stone.y);
    let size = mix(0.12, 0.30, fract(stone.y * 7.31));
    let pebble = is_stone * (1.0 - smoothstep(size * 0.82, size, stone.x));
    let dome = sqrt(max(1.0 - (stone.x / size) * (stone.x / size), 0.0));
    var bare = earth_color * mix(0.74, 1.12, grain) * mix(0.78, 1.0, smoothstep(0.3, 0.7, broad));
    bare *= 1.0 - crack * 0.5;
    let stone_color = mix(earth_color * 1.2, vec3<f32>(0.06, 0.055, 0.05), 0.6)
        * mix(0.7, 1.25, fract(stone.y * 3.77));
    // Round: bright on top and dark where it sinks into the earth.
    bare = mix(bare * mix(1.0, 0.7, is_stone * (1.0 - smoothstep(size, size * 1.35, stone.x))),
        stone_color * mix(0.45, 1.25, dome), pebble);

    // The edge between the two is frayed, like turf that thins out.
    let edge = clamp(turf + (tuft_height - 0.5) * 0.5 * turf * (1.0 - turf) * 4.0, 0.0, 1.0);
    let base = mix(bare, grown, edge) * in.color.rgb;
    let height = mix(grain * 0.12 - crack * 0.5 + pebble * dome * 0.9, tuft_height * 0.55, edge);

    // Bumps from the slope of the height, without needing it at more places.
    // After "Bump Mapping Unparametrized Surfaces on the GPU" by Morten Mikkelsen.
    let world_x = dpdx(in.world);
    let world_y = dpdy(in.world);
    let a = cross(world_y, geometric);
    let b = cross(geometric, world_x);
    let area = dot(world_x, a);
    let slope = (dpdx(height) * a + dpdy(height) * b) * sign(area);
    let strength = material.params.y * 0.035 * near * max(material.params.x, 0.05);
    let n = normalize(abs(area) * geometric - slope * strength);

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
    let color = shade(in.world, wet_n, geometric, wet_base, 0.0,
        mix(mix(0.9, 0.5, damp), 0.04, puddle), open);
    var shown = finish(color, in.world);
    if mirrors() && puddle > 0.0 {
        let v = normalize(globals.camera.xyz - in.world);
        let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(wet_n, v), 0.0), 5.0);
        let image = mirror_image(in.clip.xy, in.world, wet_n, 0.1);
        shown = mix(shown, image.rgb, clamp(fresnel + 0.3, 0.0, 1.0) * puddle * image.a);
    }
    return vec4<f32>(shown, 1.0);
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
fn flower_hidden(uv_x: f32) -> bool {
    let kind = floor(uv_x);
    return kind >= GRASS_STEM && kind < GRASS_LEAF && fract(uv_x) >= material.extra.w;
}

// A place that is never drawn, for all corners of a hidden triangle.
const NOWHERE: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// Where wind and passers-by put a vertex of a blade. W is how strong the gust is.
fn grass_place(v: VertexIn, i: InstanceIn) -> vec4<f32> {
    var world = (model_matrix(i) * vec4<f32>(v.position, 1.0)).xyz;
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
    let height = v.uv.y * v.uv.y;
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
    let place = grass_place(v, i);
    out.clip = globals.view_proj * vec4<f32>(place.xyz, 1.0);
    out.world = place.xyz;
    out.normal = world_normal(model_matrix(i), v.normal);
    out.uv = v.uv;
    out.color = vec4<f32>(i.color.rgb, place.w);
    out.origin = i.m3.xyz;
    if flower_hidden(v.uv.x) {
        out.clip = NOWHERE;
    }
    return out;
}

// For the scene depth, so that water and corners know where grass stands.
@vertex
fn vs_depth_grass(v: VertexIn, i: InstanceIn) -> @builtin(position) vec4<f32> {
    if flower_hidden(v.uv.x) {
        return NOWHERE;
    }
    return globals.view_proj * vec4<f32>(grass_place(v, i).xyz, 1.0);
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

@fragment
fn fs_sprite(in: Varyings) -> @location(0) vec4<f32> {
    let color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    return sprite_corner(index, i);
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
    let clip = globals.light_view_proj * vec4<f32>(world, 1.0);
    if max(abs(clip.x), abs(clip.y)) > 0.95 {
        return 1.0;
    }
    let lit = textureSampleCompareLevel(
        shadow_map, shadow_sampler, clip.xy * vec2<f32>(0.5, -0.5) + 0.5, clip.z - 0.0004);
    return mix(1.0, lit, globals.sun_direction.w * globals.shadows.z);
}

// Light that falls on smoke and dust. It wraps far around, because light also
// goes through them.
fn cloud_light(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let around = dot(n, globals.sun_direction.xyz) * 0.5 + 0.5;
    var light = globals.sun_color.rgb * around * soft_shadow(world) / 3.14159;
    for (var i = 0; i < i32(globals.counts.x); i++) {
        let lamp = globals.points[i];
        let offset = lamp.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.05);
        let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        let side = dot(n, offset / sqrt(distance2)) * 0.5 + 0.5;
        light += lamp.color.rgb * side * window * window / distance2 / 3.14159;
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

// Keeps what is bright enough to glow, at a quarter of the size.
@fragment
fn fs_bloom_bright(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2<f32>(textureDimensions(color_texture));
    var light = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let corner = vec2<f32>(f32(k % 2), f32(k / 2)) * 2.0 - 1.0;
        light += picture_light(clamp(uv + corner * texel, texel, 1.0 - texel));
    }
    light *= 0.25;
    let brightness = max(light.r, max(light.g, light.b));
    let threshold = globals.look_glow.y;
    let kept = smoothstep(threshold, threshold + 0.25, brightness);
    return vec4<f32>(light * kept, 1.0);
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
    light += textureSampleLevel(emissive_texture, color_sampler, uv, 0.0).rgb * globals.look_glow.x;
    light *= globals.look.x;
    let warmth = globals.look.w * 0.3;
    light *= vec3<f32>(1.0 + warmth, 1.0, 1.0 - warmth);
    let gray = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    light = max(mix(vec3<f32>(gray), light, globals.look.z), vec3<f32>(0.0));

    var seen = to_screen(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)));
    seen = (seen - 0.5) * globals.look.y + 0.5;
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

@fragment
fn fs_finish(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    var color = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb;
    if globals.counts.w > 0.5 {
        // Only the part of the glass that is below the waves, with a dark line
        // where the water clings to it.
        let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
        let depth = lens_depth(normalize(far.xyz / far.w - globals.camera.xyz));
        let wet = smoothstep(-0.002, 0.002, depth);
        color = mix(color, under_water_view(uv, in.ndc), wet);
        color *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 0.006, abs(depth))) * f32(depth > -0.5);
    }
    if globals.look_grain.y > 0.5 {
        color = apply_look(color, uv, in.ndc, in.clip.xy);
    }
    return vec4<f32>(color, 1.0);
}

// What being below the surface does to the picture: it sways, the colors
// part a little at the edges, and light falls in from above.
fn under_water_view(uv: vec2<f32>, ndc: vec2<f32>) -> vec3<f32> {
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
    let sun = globals.view_proj * vec4<f32>(globals.camera.xyz + globals.sun_direction.xyz * 100.0, 1.0);
    let towards = sun.xy / max(abs(sun.w), 0.001) * sign(sun.w);
    let offset = ndc - towards;
    let angle = atan2(offset.y, offset.x);
    let beams = smoothstep(0.52, 0.85,
        noise(vec2<f32>(angle * 7.0, t * 0.35)) * 0.6 + noise(vec2<f32>(angle * 19.0, -t * 0.5)) * 0.4);
    let reach = exp(-length(offset) * 1.1) * clamp(globals.sun_direction.y * 2.0, 0.0, 1.0);
    color += vec3<f32>(0.55, 0.85, 0.80) * beams * reach * 0.3;

    color *= mix(1.0, 0.7, smoothstep(0.35, 1.9, rim));
    return color;
}
