// Passes that only keep how far things are, or which thing it is: shadow maps and the
// scene depth.

// The shadow maps are drawn with the programs for the scene depth in here, as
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

// ---------------------------------------------------------------- scene depth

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
