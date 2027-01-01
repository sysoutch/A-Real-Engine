// Usual materials, with normal, surface and height maps, and the flat faces of the
// low-poly look.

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

// ------------------------------------------------------------------------ lit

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
// surface comes from neighboring pixels, so meshes need no tangents. `uv` has to be
// where `world` is, such as `spot`: others draw dots along the edges of triangles.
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
    // How much light comes through from behind.
    thin: f32,
};

// Which way strands go at a pixel, for what shines along them.
var<private> strand_way: vec3<f32>;

// The way down the image, over the surface.
fn way_of_strands(world: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let uv_x = dpdx(uv);
    let uv_y = dpdy(uv);
    let turned = select(-1.0, 1.0, uv_x.x * uv_y.y - uv_x.y * uv_y.x >= 0.0);
    let way = (dpdy(world) * uv_x.x - dpdx(world) * uv_y.x) * turned;
    return way * inverseSqrt(max(dot(way, way), 1e-20));
}

// Two stripes of light across strands, after Kajiya and Kay: one that is nearly white,
// and a wider one below it in the color of the strands.
fn strand_shine(to_light: vec3<f32>, v: vec3<f32>, n: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let half_way = normalize(to_light + v);
    // On the smooth surface, so that single triangles do not show.
    let way = normalize(strand_way - n * dot(strand_way, n) + vec3<f32>(1e-6, 0.0, 0.0));
    let first = dot(normalize(way - n * 0.10), half_way);
    let second = dot(normalize(way + n * 0.16), half_way);
    let sharp = pow(max(1.0 - first * first, 0.0), 90.0);
    let wide = pow(max(1.0 - second * second, 0.0), 18.0);
    let facing = clamp(dot(n, to_light) * 1.4 + 0.25, 0.0, 1.0);
    return (vec3<f32>(0.055) + base * 0.12) * sharp * facing + base * 0.30 * wide * facing;
}

fn light_along_strands(world: vec3<f32>, n: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let v = normalize(globals.camera.xyz - world);
    var color = strand_shine(globals.sun_direction.xyz, v, n, base)
        * globals.sun_color.rgb * shadow_on(world, n);
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let far = max(dot(offset, offset), 0.01);
        let ratio = far / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        color += strand_shine(normalize(offset), v, n, base)
            * light.color.rgb * window * window * lamp_cone(light, offset) / far;
    }
    return color * material.bumps.z;
}

fn lit_surface(in: Varyings, front: bool) -> LitSurface {
    var out: LitSurface;
    strand_way = way_of_strands(in.world, in.spot);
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
    bump = vec3<f32>(bump.xy * material.bumps.xy, bump.z);
    let surface = textureSampleGrad(surface_texture, color_sampler, uv, pixel_x, pixel_y).rgb;
    out.glow = textureSampleGrad(emissive_texture, color_sampler, uv, pixel_x, pixel_y).rgb * material.emissive.rgb;
    if has_height && material.extra.w < 0.5 {
        bump = bump_from_height(uv, meters, pixel_x, pixel_y);
    }
    let bumpiness = select(material.params.z, 1.0, has_height && material.extra.w < 0.5);
    let bent = bend_normal(
        geometric, in.world, in.spot, vec3<f32>(bump.xy * bumpiness, max(bump.z, 0.01)));
    out.n = select(bent, geometric, low_poly());
    out.geometric = geometric;
    out.shading = mix(1.0, surface.r, material.params.w);
    out.base = vec4<f32>(out.base.rgb * below_fur(in.uv, in.world), out.base.a);
    out.metallic = material.params.x * surface.b;
    out.roughness = material.params.y * surface.g;
    out.thin = select(material.extra.y, 0.0, material.extra.z > 0.5);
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
        let plain = unlit_color(s.base.rgb + s.glow);
        // It shines as bright as white paper, whatever its color would mean as
        // light, see fs_bloom_bright.
        let solid = material.options.x <= 0.0 && material.options.z < 0.5 && material.slant.z < 0.5;
        // The fog of the engine leaves it alone, other kinds do not.
        let foggy = globals.fog.x > 0.5 && material.slant.w < 1.5;
        let fog = select(0.0, fog_share(in.world - globals.camera.xyz), foggy);
        let shown = mix(plain, globals.horizon.rgb, fog);
        return vec4<f32>(encode_target(shown), select(alpha, 0.0, solid && keeps_light()));
    }
    let openness = s.shading * openness_at(in.clip.xy);
    var color = shade(in.world, s.n, s.geometric, s.base.rgb, s.metallic, s.roughness, openness) + s.glow;
    if material.bumps.z > 0.0 && !low_poly() {
        color += light_along_strands(in.world, s.n, s.base.rgb) * openness;
    }
    if s.thin > 0.0 {
        color += light_through(in.world, s, openness);
    }
    let shown = with_mirror_image(finish(color, in.world), in.world, s, openness);
    return vec4<f32>(shown, alpha);
}

// What shines through cloth, paper and leaves from their other side.
fn light_through(world: vec3<f32>, s: LitSurface, openness: f32) -> vec3<f32> {
    let behind = -s.geometric;
    var light = light_around(world, behind) * openness;
    let sun = max(dot(behind, globals.sun_direction.xyz), 0.0);
    if sun > 0.0 {
        light += globals.sun_color.rgb * sun * 0.318 * shadow_on(world, behind);
    }
    // It takes on more of the color on its way.
    return light * s.base.rgb * sqrt(max(s.base.rgb, vec3<f32>(0.0))) * s.thin;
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
