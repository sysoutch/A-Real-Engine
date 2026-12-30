// ----------- the shadow and the depth of a program that a script brings

// Only what is cut away counts here, not how it looks.
fn page_light(
    towards: vec3<f32>, normal: vec3<f32>, base: vec4<f32>, metal: f32, rough: f32, glow: vec3<f32>,
) -> vec3<f32> {
    return base.rgb;
}

fn page_finish(light: vec3<f32>) -> vec3<f32> {
    return light;
}

fn page_film(light: vec3<f32>) -> vec3<f32> {
    return clamp(film(max(light, vec3<f32>(0.0))), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn page_screen(light: vec3<f32>) -> vec3<f32> {
    return page_to_screen(light);
}

fn page_behind(uv: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

fn page_behind_size() -> vec2<i32> {
    return vec2<i32>(1);
}

@fragment
fn fs_own_depth(in: PageVaryings, @builtin(front_facing) front: bool) {
    page_begin(in, front);
}

@fragment
fn fs_own_object(in: PageVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    page_begin(in, front);
    return vec4<f32>(in.object, 1.0);
}
