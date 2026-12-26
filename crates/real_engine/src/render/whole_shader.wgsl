// What surrounds a program that a script brings, see `ShaderProgram` in
// own_shader.rs. This and shader.wgsl come first, then what is made for the
// program, and then the program itself: `page_corner` and `page_pixels`, which
// read and write the variables here. They think as three.js does: the camera
// looks along -Z, and what is drawn is a color for the screen.

@group(1) @binding(7) var glue_image_1: texture_2d<f32>;
@group(1) @binding(9) var<uniform> glue_values: GlueValues;

var<private> page_view: mat4x4<f32>;
var<private> page_projection: mat4x4<f32>;
var<private> page_model: mat4x4<f32>;
// Of one of many copies. Then the model is where they all begin.
var<private> page_instance: mat4x4<f32>;
var<private> page_position: vec3<f32>;
var<private> page_normal: vec3<f32>;
var<private> page_uv: vec2<f32>;
var<private> page_color: vec3<f32>;
var<private> page_tint: vec4<f32>;
var<private> page_extra: array<vec4<f32>, 4>;
var<private> page_clip: vec4<f32>;
var<private> page_point: f32;
var<private> page_world: vec3<f32>;
// What goes from corners to pixels.
var<private> page_pass: array<vec4<f32>, 9>;

var<private> page_in: Varyings;
var<private> page_front: bool;
var<private> page_pixel: vec4<f32>;
// What was lit, for its mirror images.
var<private> page_lit: LitSurface;
var<private> page_lit_at: vec3<f32>;
var<private> page_open: f32;
// The light above white, which a color for the screen does not hold.
var<private> page_above: vec3<f32>;
// The program finished its light with film and fog.
var<private> page_finished: bool;

// ------------------------------------------------------------- the camera

fn page_row(row: i32) -> vec3<f32> {
    let m = globals.view_proj;
    return vec3<f32>(m[0][row], m[1][row], m[2][row]);
}

// Shows things as large from afar as from near.
fn page_is_flat() -> bool {
    let depth = page_row(3);
    return dot(depth, depth) < 1e-12;
}

fn page_find_camera() {
    let right = normalize(page_row(0));
    let up = normalize(page_row(1));
    var back = cross(right, up);
    if !page_is_flat() {
        back = -normalize(page_row(3));
    }
    let at = globals.camera.xyz;
    page_view = mat4x4<f32>(
        vec4<f32>(right.x, up.x, back.x, 0.0),
        vec4<f32>(right.y, up.y, back.y, 0.0),
        vec4<f32>(right.z, up.z, back.z, 0.0),
        vec4<f32>(-dot(right, at), -dot(up, at), -dot(back, at), 1.0));
    page_projection = globals.view_proj * mat4x4<f32>(
        vec4<f32>(right, 0.0), vec4<f32>(up, 0.0), vec4<f32>(back, 0.0), vec4<f32>(at, 1.0));
}

fn page_normal_matrix() -> mat3x3<f32> {
    let x = page_model[0].xyz;
    let y = page_model[1].xyz;
    let z = page_model[2].xyz;
    let size = dot(x, cross(y, z));
    let k = 1.0 / select(size, 1e-9, abs(size) < 1e-9);
    return mat3x3<f32>(
        page_turned(cross(y, z) * k), page_turned(cross(z, x) * k), page_turned(cross(x, y) * k));
}

// A direction in the world as the camera sees it.
fn page_turned(direction: vec3<f32>) -> vec3<f32> {
    return (page_view * vec4<f32>(direction, 0.0)).xyz;
}

fn page_turned_back(direction: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(page_view[0].xyz, direction), dot(page_view[1].xyz, direction), dot(page_view[2].xyz, direction));
}

// ------------------------------------------------------------- the corners

fn page_put(place: vec3<f32>) {
    page_world = (page_instance * page_model * vec4<f32>(place, 1.0)).xyz;
}

fn page_vertex(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> PageVaryings {
    page_find_camera();
    let still = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    if PAGE_COPIES {
        page_model = still;
        page_instance = m;
    } else {
        page_model = m;
        page_instance = still;
    }
    page_position = v.position;
    page_normal = unfold(v.normal);
    page_uv = v.uv;
    page_color = v.color.rgb;
    page_tint = i.color;
    page_put(v.position);
    page_clip = globals.view_proj * vec4<f32>(page_world, 1.0);
    page_corner();
    var out: PageVaryings;
    out.clip = page_clip;
    out.world = page_world;
    out.normal = world_normal(m, page_normal);
    out.uv = shown_uv(v.uv);
    out.color = i.color * v.color;
    out.origin = i.m3.xyz;
    out.object = i.region.yzw;
    return page_packed(out);
}

// -------------------------------------------------------------- the pixels

fn page_begin(in: PageVaryings, front: bool) {
    page_find_camera();
    page_in = Varyings(in.clip, in.world, in.normal, in.uv, in.color, in.origin, in.uv);
    page_front = front;
    page_pixel = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    page_unpacked(in);
    page_pixels();
}

fn page_view_normal() -> vec3<f32> {
    return page_turned(normalize(page_in.normal));
}

fn page_view_position() -> vec3<f32> {
    return -(page_view * vec4<f32>(page_in.world, 1.0)).xyz;
}

fn page_flip(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x, 1.0 - uv.y);
}

// The pixel, counted from the bottom left as pages do.
fn page_place() -> vec4<f32> {
    let height = 2.0 * pixels_per_meter(1.0) / max(length(page_row(1)), 1e-9);
    return vec4<f32>(page_in.clip.x, height - page_in.clip.y, page_in.clip.zw);
}

fn page_map() -> vec4<f32> {
    return textureSample(color_texture, color_sampler, page_in.uv);
}

fn page_surface() -> vec3<f32> {
    return textureSample(surface_texture, color_sampler, page_in.uv).rgb;
}

fn page_glow() -> vec3<f32> {
    return textureSample(emissive_texture, color_sampler, page_in.uv).rgb;
}

fn page_bump(normal: vec3<f32>) -> vec3<f32> {
    let bump = read_bump(textureSample(normal_texture, color_sampler, page_in.uv).xyz);
    let bent = vec3<f32>(bump.xy * material.params.z, max(bump.z, 0.01));
    return page_turned(bend_normal(page_turned_back(normal), page_in.world, page_in.uv, bent));
}

fn page_is_cut() -> bool {
    return is_cut(page_in.world);
}

// The planes that cut it, as the camera sees them.
fn page_planes() -> array<vec4<f32>, 4> {
    var all: array<vec4<f32>, 4>;
    for (var k = 0; k < 4; k++) {
        let plane = material.cuts[k];
        all[k] = vec4<f32>(page_turned(plane.xyz), dot(plane.xyz, globals.camera.xyz) + plane.w);
    }
    return all;
}

// The images of the material, from 0 on: color, normals, surface, glow, and two more.
fn page_image_0(uv: vec2<f32>) -> vec4<f32> { return textureSample(color_texture, color_sampler, uv); }
fn page_image_1(uv: vec2<f32>) -> vec4<f32> { return textureSample(normal_texture, color_sampler, uv); }
fn page_image_2(uv: vec2<f32>) -> vec4<f32> { return textureSample(surface_texture, color_sampler, uv); }
fn page_image_3(uv: vec2<f32>) -> vec4<f32> { return textureSample(emissive_texture, color_sampler, uv); }
fn page_image_4(uv: vec2<f32>) -> vec4<f32> { return textureSample(height_texture, color_sampler, uv); }
fn page_image_5(uv: vec2<f32>) -> vec4<f32> { return textureSample(glue_image_1, color_sampler, uv); }
fn page_image_at_0(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(color_texture, color_sampler, uv, level); }
fn page_image_at_1(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(normal_texture, color_sampler, uv, level); }
fn page_image_at_2(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(surface_texture, color_sampler, uv, level); }
fn page_image_at_3(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(emissive_texture, color_sampler, uv, level); }
fn page_image_at_4(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(height_texture, color_sampler, uv, level); }
fn page_image_at_5(uv: vec2<f32>, level: f32) -> vec4<f32> { return textureSampleLevel(glue_image_1, color_sampler, uv, level); }
// The middle of the pixel there, so that nothing of its neighbors is mixed in.
fn page_pixel_of(uv: vec2<f32>, size: vec2<u32>) -> vec2<f32> {
    let whole = vec2<f32>(size);
    return (floor(uv * whole) + 0.5) / whole;
}
fn page_image_sharp_0(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(color_texture, color_sampler, page_pixel_of(uv, textureDimensions(color_texture)), dpdx(uv), dpdy(uv)); }
fn page_image_sharp_1(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(normal_texture, color_sampler, page_pixel_of(uv, textureDimensions(normal_texture)), dpdx(uv), dpdy(uv)); }
fn page_image_sharp_2(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(surface_texture, color_sampler, page_pixel_of(uv, textureDimensions(surface_texture)), dpdx(uv), dpdy(uv)); }
fn page_image_sharp_3(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(emissive_texture, color_sampler, page_pixel_of(uv, textureDimensions(emissive_texture)), dpdx(uv), dpdy(uv)); }
fn page_image_sharp_4(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(height_texture, color_sampler, page_pixel_of(uv, textureDimensions(height_texture)), dpdx(uv), dpdy(uv)); }
fn page_image_sharp_5(uv: vec2<f32>) -> vec4<f32> { return textureSampleGrad(glue_image_1, color_sampler, page_pixel_of(uv, textureDimensions(glue_image_1)), dpdx(uv), dpdy(uv)); }
fn page_size_0() -> vec2<i32> { return vec2<i32>(textureDimensions(color_texture)); }
fn page_size_1() -> vec2<i32> { return vec2<i32>(textureDimensions(normal_texture)); }
fn page_size_2() -> vec2<i32> { return vec2<i32>(textureDimensions(surface_texture)); }
fn page_size_3() -> vec2<i32> { return vec2<i32>(textureDimensions(emissive_texture)); }
fn page_size_4() -> vec2<i32> { return vec2<i32>(textureDimensions(height_texture)); }
fn page_size_5() -> vec2<i32> { return vec2<i32>(textureDimensions(glue_image_1)); }

// --------------------------------------------- what differs from language to language

fn page_mod_1(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn page_mod_2(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return a - b * floor(a / b); }
fn page_mod_3(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return a - b * floor(a / b); }
fn page_mod_4(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> { return a - b * floor(a / b); }

// Browsers refuse the usual one where the first edge is the larger one.
fn page_smoothstep_1(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}
fn page_smoothstep_2(a: vec2<f32>, b: vec2<f32>, x: vec2<f32>) -> vec2<f32> {
    let t = clamp((x - a) / (b - a), vec2<f32>(0.0), vec2<f32>(1.0));
    return t * t * (3.0 - 2.0 * t);
}
fn page_smoothstep_3(a: vec3<f32>, b: vec3<f32>, x: vec3<f32>) -> vec3<f32> {
    let t = clamp((x - a) / (b - a), vec3<f32>(0.0), vec3<f32>(1.0));
    return t * t * (3.0 - 2.0 * t);
}
fn page_smoothstep_4(a: vec4<f32>, b: vec4<f32>, x: vec4<f32>) -> vec4<f32> {
    let t = clamp((x - a) / (b - a), vec4<f32>(0.0), vec4<f32>(1.0));
    return t * t * (3.0 - 2.0 * t);
}

fn page_to_screen(light: vec3<f32>) -> vec3<f32> {
    return to_screen(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)));
}
