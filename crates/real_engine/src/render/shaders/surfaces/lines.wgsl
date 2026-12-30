// Lines, such as those of the grid in the editor.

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
    let fog = select(0.0, fog_share(in.world - globals.camera.xyz), globals.fog.x > 0.5);
    return vec4<f32>(encode_target(mix(in.color.rgb, globals.horizon.rgb, fog)), in.color.a);
}
