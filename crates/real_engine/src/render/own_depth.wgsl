// --------------- the shadow and the depth of a surface with its own shader

// Nothing is drawn yet that could be seen through it.
fn behind(at: Place, bend: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(0.0);
}

// Leaves out what the shader cuts away.
fn glue_cut(in: GlueVaryings, front: bool) {
    if is_cut(in.world) {
        discard;
    }
    if material.options.x <= 0.0 {
        return;
    }
    glue_load();
    let base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    var look: Look;
    look.color = base.rgb;
    look.alpha = base.a;
    look.normal = normalize(in.normal);
    look.metal = material.params.x;
    look.roughness = material.params.y;
    look.shade = 1.0;
    look.glow = material.emissive.rgb;
    look.behind = vec4<f32>(0.0);
    look = glue_surface(glue_place(in, front), look);
    if look.alpha < material.options.x {
        discard;
    }
}

@fragment
fn fs_own_depth(in: GlueVaryings, @builtin(front_facing) front: bool) {
    glue_cut(in, front);
}

@fragment
fn fs_own_object(in: GlueVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    glue_cut(in, front);
    return vec4<f32>(in.object, 1.0);
}
