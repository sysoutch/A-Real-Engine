// What surrounds the shader file of a project, see own_shader.rs. The rest of
// `shaders` and this come first, then what is made for the file, and then the file.

// ------------------------------------------------- what a shader file can use

// A place on a surface.
struct Place {
    world: vec3<f32>,
    // The same place inside the mesh, before anything moved it.
    local: vec3<f32>,
    // Where the surface faces, without its bumps.
    normal: vec3<f32>,
    uv: vec2<f32>,
    // Towards the camera, and how far away it is.
    view: vec3<f32>,
    distance: f32,
    // Where the object is.
    origin: vec3<f32>,
    // Painted into the mesh.
    color: vec4<f32>,
    // On the screen, in pixels.
    pixel: vec2<f32>,
    // Seen from outside.
    front: bool,
    // Seconds since the start.
    time: f32,
};

// What the light falls on.
struct Look {
    color: vec3<f32>,
    alpha: f32,
    // Where the surface faces, with its bumps.
    normal: vec3<f32>,
    metal: f32,
    roughness: f32,
    // 1 where nothing around keeps the light away.
    shade: f32,
    glow: vec3<f32>,
    // What shows through where alpha is below 1, from `behind`.
    behind: vec4<f32>,
};

// A corner of the mesh, in the world.
struct Point {
    position: vec3<f32>,
    normal: vec3<f32>,
    // Inside the mesh.
    local: vec3<f32>,
    uv: vec2<f32>,
    color: vec4<f32>,
    origin: vec3<f32>,
    time: f32,
};

// Where on the image the middle of the pixel is. `at.uv` can lie beside it at the
// edges of triangles, and then bumps would show dots there.
var<private> glue_spot: vec2<f32>;

// Turns the normal by a direction as normal maps have it: X to the right of the
// image, Y to its top, Z out of the surface.
fn bumped(at: Place, direction: vec3<f32>) -> vec3<f32> {
    return bend_normal(at.normal, at.world, glue_spot, direction);
}

// How a direction in the world looks on the screen: X to the right and Y down,
// as pixels count. This is what `behind` takes.
fn on_screen(direction: vec3<f32>) -> vec2<f32> {
    let m = globals.view_proj;
    let right = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let up = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    return vec2<f32>(dot(direction, right), -dot(direction, up));
}

// ----------------------------------------------------------------- the engine

@group(1) @binding(7) var glue_image_1: texture_2d<f32>;

struct GlueValues {
    slots: array<vec4<f32>, 16>,
};
@group(1) @binding(9) var<uniform> glue_values: GlueValues;

struct GlueVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) origin: vec3<f32>,
    @location(5) spot: vec2<f32>,
    @location(6) local: vec3<f32>,
    @location(7) @interpolate(flat) object: vec3<f32>,
};

fn glue_corner(v: VertexIn, i: InstanceIn, m: mat4x4<f32>) -> GlueVaryings {
    glue_load();
    var point: Point;
    point.position = (m * vec4<f32>(v.position, 1.0)).xyz;
    point.normal = world_normal(m, unfold(v.normal));
    point.local = v.position;
    point.uv = shown_uv(v.uv);
    point.color = i.color * v.color;
    point.origin = i.m3.xyz;
    point.time = globals.camera.w;
    point = glue_vertex(point);
    var out: GlueVaryings;
    out.clip = globals.view_proj * vec4<f32>(point.position, 1.0);
    out.world = point.position;
    out.normal = point.normal;
    out.uv = point.uv;
    out.color = point.color;
    out.origin = i.m3.xyz;
    out.spot = point.uv;
    out.local = v.position;
    out.object = i.region.yzw;
    return out;
}

@vertex
fn vs_own(v: VertexIn, i: InstanceIn) -> GlueVaryings {
    return glue_corner(v, i, model_matrix(i));
}

@vertex
fn vs_own_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> GlueVaryings {
    return glue_corner(v, i, skin_matrix(i, b));
}

fn glue_place(in: GlueVaryings, front: bool) -> Place {
    glue_spot = in.spot;
    var at: Place;
    let to_camera = globals.camera.xyz - in.world;
    at.world = in.world;
    at.local = in.local;
    at.normal = normalize(in.normal) * select(-1.0, 1.0, front);
    at.uv = in.uv;
    at.distance = length(to_camera);
    at.view = to_camera / max(at.distance, 0.0001);
    at.origin = in.origin;
    at.color = in.color;
    at.pixel = in.clip.xy;
    at.front = front;
    at.time = globals.camera.w;
    return at;
}
