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
    counts: vec4<f32>,        // point lights, ambient
    points: array<PointLight, 8>,
};

struct Material {
    color: vec4<f32>,
    color2: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
    options: vec4<f32>,       // cutout limit, unlit, see-through
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var bone_texture: texture_2d<f32>; // three texels per bone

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

// ACES curve fit by Krzysztof Narkowicz.
fn finish(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let fog = 1.0 - exp(-length(offset) * globals.horizon.a);
    let fogged = mix(color, globals.horizon.rgb, fog);
    let x = fogged * 0.8;
    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return encode_target(clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let clip = globals.light_view_proj * vec4<f32>(world + normal * 0.04, 1.0);
    let uv = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = 1.0 / 2048.0;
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
    return mix(1.0, mix(lit / 9.0, 1.0, outside), globals.sun_direction.w);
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

fn shade(
    world: vec3<f32>, n: vec3<f32>, geometric: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness_in: f32, openness: f32,
) -> vec3<f32> {
    let roughness = clamp(roughness_in, 0.045, 1.0);
    let v = normalize(globals.camera.xyz - world);
    var color = light_term(n, v, globals.sun_direction.xyz, base, metallic, roughness)
        * globals.sun_color.rgb * shadow(world, geometric);

    for (var i = 0; i < i32(globals.counts.x); i++) {
        let light = globals.points[i];
        let offset = light.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.01);
        let ratio = distance2 / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        color += light_term(n, v, normalize(offset), base, metallic, roughness)
            * light.color.rgb * window * window / distance2;
    }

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

// -------------------------------------------------------------------- lit

fn mesh_varyings(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> Varyings {
    var out: Varyings;
    let world = m * vec4<f32>(v.position, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = world_normal(m, v.normal);
    out.uv = v.uv;
    out.color = i.color * v.color;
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

    let geometric = normalize(in.normal) * select(-1.0, 1.0, front);
    let n = bend_normal(
        geometric, in.world, in.uv, vec3<f32>(bump.xy * material.params.z, max(bump.z, 0.01)));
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
    let openness = mix(1.0, surface.r, material.params.w);
    let color = shade(in.world, n, geometric, base.rgb,
        material.params.x * surface.b, material.params.y * surface.g, openness) + glow;
    return vec4<f32>(finish(color, in.world), alpha);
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
    return out;
}

@fragment
fn fs_water(in: Varyings) -> @location(0) vec4<f32> {
    let t = globals.camera.w * material.params.y;
    let size = max(material.params.z, 0.01);
    let p = in.world.xz / size;
    let to_camera = globals.camera.xyz - in.world;
    let v = normalize(to_camera);

    // Fine ripples fade out with distance so they do not shimmer.
    let detail = 1.0 / (1.0 + length(to_camera) * 0.05);
    let e = 0.08;
    let ripple_p = p * 2.6 + vec2<f32>(t * 0.45, t * 0.3);
    let r0 = fbm(ripple_p);
    let ripple = vec2<f32>(
        fbm(ripple_p + vec2<f32>(e, 0.0)) - r0,
        fbm(ripple_p + vec2<f32>(0.0, e)) - r0) / e;
    let slope = waves(p, t).yz * material.params.x / size + ripple * 0.10 * detail;
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    let nv = max(dot(n, v), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    let sun = globals.sun_direction.xyz;
    let lit = shadow(in.world, n);

    // Looking straight down shows the deep color, and crests let light through.
    let crest = smoothstep(-0.4, 1.0, in.uv.x);
    let depth_mix = clamp(0.25 + crest * 0.45 + (1.0 - nv) * 0.3, 0.0, 1.0);
    var body = mix(material.color2.rgb, material.color.rgb, depth_mix) * in.color.rgb;
    let daylight = globals.sun_color.rgb * max(sun.y, 0.0) * lit * 0.28
        + globals.horizon.rgb * globals.counts.y * 0.6;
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
    let foam = gather * mix(lace, 1.0, gather * 0.35) * material.params.w;
    color = mix(color, vec3<f32>(0.92, 0.97, 1.0) * daylight * 1.3, foam);

    let alpha = clamp(mix(0.78, 1.0, fresnel) + foam, 0.0, 1.0);
    return vec4<f32>(finish(color, in.world), alpha);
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

@fragment
fn fs_snow_ice(in: Varyings) -> @location(0) vec4<f32> {
    let geometric = normalize(in.normal);
    let v = normalize(globals.camera.xyz - in.world);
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

    // Snow: soft bumps, bluish shade, and grains that glint as the view moves.
    let snow_n = normalize(geometric - bump * 0.10);
    let snow_base = material.color.rgb * mix(vec3<f32>(0.80, 0.88, 1.0), vec3<f32>(1.0), drift);
    var snow_color = shade(in.world, snow_n, geometric, snow_base, 0.0, 0.85, 1.0);

    let grain_cell = floor(p * 70.0);
    let grain = hash2(grain_cell);
    let tilt = vec3<f32>(
        hash2(grain_cell + 11.0), hash2(grain_cell + 23.0), hash2(grain_cell + 37.0)) - 0.5;
    let grain_n = normalize(geometric + tilt * 1.4);
    let glint = pow(max(dot(grain_n, normalize(v + globals.sun_direction.xyz)), 0.0), 180.0);
    let near = 1.0 - smoothstep(6.0, 28.0, distance(globals.camera.xyz, in.world));
    snow_color += globals.sun_color.rgb * glint * step(0.82, grain) * 1.6
        * near * material.params.y * shadow(in.world, geometric);

    // Ice: glossy, with cracks at two depths and a pale rim.

    var ice_base = mix(material.color2.rgb * 0.55, material.color2.rgb, clouds);
    ice_base = mix(ice_base, vec3<f32>(0.80, 0.93, 1.0),
        clamp(surface_crack * 0.75 + deep_crack * 0.28, 0.0, 1.0) * material.params.z);
    let ice_n = normalize(geometric + bump * 0.03);
    var ice_color = shade(in.world, ice_n, geometric, ice_base, 0.0,
        mix(0.10, 0.45, surface_crack), 1.0);
    let rim = pow(1.0 - max(dot(ice_n, v), 0.0), 3.0);
    ice_color += material.color2.rgb * rim * globals.horizon.rgb * 0.45;

    let color = mix(ice_color, snow_color, snow) * in.color.rgb;
    return vec4<f32>(finish(color, in.world), 1.0);
}

// ------------------------------------------------------------------ grass

@vertex
fn vs_grass(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    var world = (model_matrix(i) * vec4<f32>(v.position, 1.0)).xyz;
    let t = globals.camera.w * material.params.y;
    // Broad gusts roll across the field, with a small flutter per blade.
    let gust = noise(world.xz * 0.16 - vec2<f32>(t * 0.9, t * 0.55));
    let flutter = sin(t * 5.0 + v.uv.x * 40.0 + world.x) * 0.12;
    let bend = (gust * 1.3 - 0.25 + flutter) * material.params.x * v.uv.y * v.uv.y;
    world += vec3<f32>(bend * 0.85, -abs(bend) * 0.25, bend * 0.5);
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = world_normal(model_matrix(i), v.normal);
    out.uv = v.uv;
    out.color = vec4<f32>(i.color.rgb, gust);
    return out;
}

@fragment
fn fs_grass(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let height = in.uv.y;
    let v = normalize(globals.camera.xyz - in.world);
    let sun = globals.sun_direction.xyz;
    let blade_n = normalize(in.normal) * select(-1.0, 1.0, front);
    // Mostly the ground's normal, so the field reads as one soft surface.
    let n = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), blade_n, 0.35));

    let patches = fbm(in.world.xz * 0.22);
    var tip = material.color.rgb;
    let warm = tip * vec3<f32>(1.35, 1.0, 0.55);
    let cool = tip * vec3<f32>(0.55, 0.85, 0.75);
    tip = mix(tip, mix(cool, warm, smoothstep(0.3, 0.7, patches)), 0.6 * material.params.z);
    tip *= mix(0.82, 1.15, in.uv.x);
    let base = mix(material.color2.rgb, tip, smoothstep(0.0, 0.95, height)) * in.color.rgb;

    // Two soft light bands give the painted look.
    let lit = shadow(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let diffuse = max(dot(n, sun), 0.0) * lit;
    let band = smoothstep(0.12, 0.30, diffuse) * 0.55 + smoothstep(0.55, 0.78, diffuse) * 0.45;
    let occlusion = mix(0.35, 1.0, height);
    var color = base * (globals.sun_color.rgb * band * 0.36
        + (globals.sky.rgb + globals.horizon.rgb) * 0.5 * globals.counts.y) * occlusion;

    // Sunlight shining through thin blades, and a sheen where gusts pass.
    let through = pow(max(dot(-v, sun), 0.0), 3.0) * height * lit;
    color += tip * globals.sun_color.rgb * through * 0.35;
    color += tip * smoothstep(0.62, 0.9, in.color.a) * height * height * 0.35 * lit;
    return vec4<f32>(finish(color, in.world), 1.0);
}

// ---------------------------------------------------- sprites, billboards

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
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
    return out;
}

@fragment
fn fs_sprite(in: Varyings) -> @location(0) vec4<f32> {
    let color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}
