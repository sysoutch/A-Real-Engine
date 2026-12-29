// ------------------------------- the picture of a surface with its own shader

// How much nearer than the glass something can be and still show, in meters.
const GLUE_NEARER: f32 = 0.6;

// What is behind a see-through surface, as light, and moved a little: `bend` is
// in heights of the picture. The last number is 0 where that is not known, such
// as with low quality. Then the surface is blended over the picture instead.
fn behind(at: Place, bend: vec2<f32>) -> vec4<f32> {
    if globals.flat_counts.z < 0.5 || material.options.z < 0.5 {
        return vec4<f32>(0.0);
    }
    let size = vec2<f32>(textureDimensions(scene_color));
    let own = dot(at.world - globals.camera.xyz, glue_forward());
    let edge = size - 0.5;
    let moved = bend * size.y;
    let there = clamp(at.pixel + moved, vec2<f32>(0.5), edge);
    // Things in front of the glass are not seen through it. This fades out, for
    // what is inside of a bottle can be nearer than the glass at its side.
    let nearer = own - scene_distance(there);
    let kept = 1.0 - smoothstep(GLUE_NEARER * 0.5, GLUE_NEARER, nearer);
    let pixel = clamp(at.pixel + moved * kept, vec2<f32>(0.5), edge);
    let seen = textureSampleLevel(scene_color, trail_sampler, pixel / size, 0.0).rgb;
    let stored = select(seen, to_light(seen), globals.sky.a > 0.5);
    return vec4<f32>(stored_light(stored), 1.0);
}

// Where the camera looks.
fn glue_forward() -> vec3<f32> {
    let m = globals.view_proj;
    return normalize(vec3<f32>(m[0].w, m[1].w, m[2].w) + vec3<f32>(0.0, 0.0, 1e-9));
}

struct GlueSeen {
    surface: LitSurface,
    behind: vec4<f32>,
};

// Lets the file of the project change a surface.
fn glue_change(in: GlueVaryings, front: bool, before: LitSurface) -> GlueSeen {
    var s = before;
    var look: Look;
    look.color = s.base.rgb;
    look.alpha = s.base.a;
    look.normal = s.n;
    look.metal = s.metallic;
    look.roughness = s.roughness;
    look.shade = s.shading;
    look.glow = s.glow;
    look.behind = vec4<f32>(0.0);
    look = glue_surface(glue_place(in, front), look);
    s.base = vec4<f32>(max(look.color, vec3<f32>(0.0)), clamp(look.alpha, 0.0, 1.0));
    s.n = normalize(look.normal);
    s.metallic = clamp(look.metal, 0.0, 1.0);
    s.roughness = clamp(look.roughness, 0.0, 1.0);
    s.shading = clamp(look.shade, 0.0, 1.0);
    s.glow = look.glow;
    return GlueSeen(s, look.behind);
}

fn glue_over(behind: vec4<f32>, shown: vec4<f32>) -> vec4<f32> {
    if behind.a <= 0.0 {
        return shown;
    }
    let through = encode_target(store_light(max(behind.rgb, vec3<f32>(0.0))));
    return vec4<f32>(mix(through, shown.rgb, shown.a), 1.0);
}

fn glue_plain(in: GlueVaryings) -> Varyings {
    return Varyings(in.clip, in.world, in.normal, in.uv, in.color, in.origin, in.spot);
}

@fragment
fn fs_own(in: GlueVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    glue_load();
    let plain = glue_plain(in);
    let seen = glue_change(in, front, lit_surface(plain, front));
    return glue_over(seen.behind, lit_picture(plain, seen.surface));
}

@fragment
fn fs_own_toon(in: GlueVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    glue_load();
    let plain = glue_plain(in);
    let seen = glue_change(in, front, toon_surface(plain, front));
    return glue_over(seen.behind, toon_picture(plain, front, seen.surface));
}

// A small stand-in until a browser has translated the large ones: the file of the
// project decides about the surface as usual, and only the light on it is simple.
@fragment
fn fs_own_simple(in: GlueVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    glue_load();
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let facing = select(smooth_n, facet(in.world, smooth_n), low_poly());
    var before: LitSurface;
    before.base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    before.n = facing;
    before.geometric = facing;
    before.metallic = material.params.x;
    before.roughness = material.params.y;
    before.shading = 1.0;
    before.glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;
    let seen = glue_change(in, front, before);
    let s = seen.surface;
    if (material.options.x > 0.0 && s.base.a < material.options.x) || is_cut(in.world) {
        discard;
    }
    let alpha = select(1.0, s.base.a, material.options.z > 0.5);
    if material.options.y > 0.5 {
        return glue_over(seen.behind, vec4<f32>(encode_target(unlit_color(s.base.rgb + s.glow)), alpha));
    }
    let lit = max(dot(s.n, globals.sun_direction.xyz), 0.0) * shadow_on(in.world, facing);
    let light = (simple_light(s.base.rgb, in.world, s.n, lit) + simple_lamps(s.base.rgb, s.n, in.world)) * s.shading;
    return glue_over(seen.behind, vec4<f32>(simple_fog(light + s.glow, in.world), alpha));
}
